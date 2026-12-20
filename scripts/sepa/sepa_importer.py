#!/usr/bin/env python3
"""Motor paralelo de extracción, consolidación e ingesta SEPA para Mini-ERP.

Usa exclusivamente biblioteca estándar de Python >= 3.9. Crea un cache SQLite
auxiliar para acelerar re-ejecuciones, soporta resume idempotente por lote,
HTTP Keep-Alive sobre POST /api/v1/ingesta/lote, soporte opcional para
POST /mcp y autodescarga atómica del último ZIP SEPA (--auto-download).
"""

from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import html.parser
import http.client
import io
import json
import os
import re
import socket
import sqlite3
import sys
import time
import unicodedata
import urllib.error
import urllib.parse
import urllib.request
import uuid
import zipfile
from collections import Counter, defaultdict
from decimal import Decimal, InvalidOperation, ROUND_HALF_UP
from pathlib import Path
from typing import Any

MAX_FILAS_LOTE = 1_000
MAX_JSON_BYTES = 1_850_000  # Margen seguro debajo de MAX_PAYLOAD_BYTES (2 MiB)
MCP_PROTOCOL_VERSION = "2025-03-26"
DEFAULT_SEPA_DATASET_URL = "https://datos.produccion.gob.ar/dataset/sepa-precios"
DEFAULT_DOWNLOAD_DIR = ".sepa-import/downloads"
DEFAULT_DOWNLOAD_TIMEOUT = 60.0
DEFAULT_CONFIG_PATH = ".sepa-import/config.json"
DOWNLOAD_CHUNK_BYTES = 64 * 1024

INVALID_MARCAS = {
    "",
    "-",
    ".",
    "S/M",
    "S.M.",
    "SM",
    "SIN MARCA",
    "N/A",
    "NA",
    "GENERICO",
    "GENÉRICO",
    "OTROS",
    "OTRO",
    "NO INFORMADA",
    "NO INFORMADO",
    "SIN DATOS",
    "NULL",
    "NONE",
}

UNIDAD_MAP = {
    "UN": "UN",
    "U": "UN",
    "UNI": "UN",
    "UNID": "UN",
    "UNIDAD": "UN",
    "UNIDADES": "UN",
    "UD": "UN",
    "EA": "UN",
    "PZA": "UN",
    "PIEZA": "UN",
    "KG": "KG",
    "KGR": "KG",
    "KGS": "KG",
    "KILO": "KG",
    "KILOS": "KG",
    "KILOGRAMO": "KG",
    "KILOGRAMOS": "KG",
    "GR": "GR",
    "G": "GR",
    "GRS": "GR",
    "GRAMO": "GR",
    "GRAMOS": "GR",
    "LT": "LT",
    "L": "LT",
    "LTS": "LT",
    "LITRO": "LT",
    "LITROS": "LT",
    "ML": "ML",
    "CC": "ML",
    "CM3": "ML",
    "CMQ": "ML",
    "MILILITRO": "ML",
    "MILILITROS": "ML",
    "MT": "MT",
    "M": "MT",
    "MTS": "MT",
    "METRO": "MT",
    "METROS": "MT",
    "PCK": "PACK",
    "PACK": "PACK",
    "PAQ": "PACK",
    "PAQUETE": "PACK",
}

_SPACE_RE = re.compile(r"\s+")
_BEARER_RE = re.compile(r"(?i)\b(bearer)\s+[A-Za-z0-9._~+/=-]+")
_CENT = Decimal("100")


class SepaDownloadError(RuntimeError):
    """Error explícito durante descubrimiento o descarga del dataset SEPA."""


def redact_secrets(text: str, token: str = "") -> str:
    """Enmascara tokens Bearer o el token explícito antes de loguear o persistir errores."""
    out = _BEARER_RE.sub(r"\1 [REDACTED]", text)
    if token and token.strip():
        out = out.replace(token.strip(), "[REDACTED]")
    return out


def sanitize_for_log(obj: Any, token: str = "") -> Any:
    """Recorre estructuras JSON eliminando/enmascarando campos sensibles o tokens."""
    if isinstance(obj, str):
        return redact_secrets(obj, token)
    if isinstance(obj, list):
        return [sanitize_for_log(x, token) for x in obj]
    if isinstance(obj, dict):
        cleaned: dict[str, Any] = {}
        for k, v in obj.items():
            kl = str(k).lower()
            if kl in ("token", "api_token", "authorization", "bearer"):
                cleaned[k] = "[REDACTED]"
            else:
                cleaned[k] = sanitize_for_log(v, token)
        return cleaned
    return obj


def clean_text(raw: str) -> str:
    return _SPACE_RE.sub(" ", raw.strip())


def normalize_unidad(raw: str) -> str:
    key = clean_text(raw).upper()
    return UNIDAD_MAP.get(key, "UN")


def sanitize_marca_sqlite(raw: str) -> str:
    """Normaliza diacríticos a ASCII y evita mayúsculas no-ASCII para alinear SQLite LOWER() con Rust to_lowercase()."""
    decomposed = unicodedata.normalize("NFKD", raw)
    stripped = "".join(ch for ch in decomposed if unicodedata.category(ch) != "Mn")
    cleaned = "".join(
        ch.lower() if (not ch.isascii() and ch.lower() != ch) else ch
        for ch in stripped
    )
    return clean_text(cleaned)[:80]


def normalize_marca(raw: str) -> str | None:
    val = clean_text(raw)
    if not val:
        return None
    if val.upper() in INVALID_MARCAS:
        return None
    norm = sanitize_marca_sqlite(val)
    if not norm or norm.upper() in INVALID_MARCAS:
        return None
    return norm


def parse_price_centavos(raw: str) -> int | None:
    s = raw.strip().replace(",", ".")
    if not s:
        return None
    try:
        dec = Decimal(s)
    except InvalidOperation:
        return None
    if not dec.is_finite() or dec <= 0:
        return None
    cents = int((dec * _CENT).quantize(Decimal("1"), rounding=ROUND_HALF_UP))
    return cents if cents > 0 else None


def normalize_cuit(raw: str) -> str:
    return "".join(ch for ch in raw if ch.isdigit())


def deterministic_uuid_v4(seed: str) -> str:
    digest = bytearray(hashlib.sha256(seed.encode("utf-8")).digest()[:16])
    digest[6] = (digest[6] & 0x0F) | 0x40
    digest[8] = (digest[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(digest)))


def compute_zip_fingerprint(zip_path: Path) -> str:
    st = zip_path.stat()
    raw = f"{zip_path.name}|{st.st_size}|{int(st.st_mtime)}"
    return hashlib.sha256(raw.encode("utf-8")).hexdigest()[:16]


class _ZipLinkParser(html.parser.HTMLParser):
    """Parser HTML minimalista (stdlib) para extraer enlaces a archivos .zip."""

    def __init__(self) -> None:
        super().__init__()
        self.links: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag.lower() != "a":
            return
        for key, value in attrs:
            if key.lower() == "href" and value:
                href = value.strip()
                parsed_path = urllib.parse.urlparse(href).path.lower()
                if parsed_path.endswith(".zip"):
                    self.links.append(href)


def _derive_ckan_package_show_url(dataset_url: str) -> str:
    parsed = urllib.parse.urlparse(dataset_url.strip())
    if not parsed.scheme or not parsed.netloc:
        raise SepaDownloadError(
            f"URL de dataset SEPA inválida: {dataset_url}. Usá --zip <ruta-local>."
        )
    if "package_show" in parsed.path:
        return dataset_url.strip()
    parts = [p for p in parsed.path.split("/") if p]
    if "dataset" in parts:
        idx = parts.index("dataset")
        if idx + 1 < len(parts):
            dataset_id = parts[idx + 1]
            return urllib.parse.urlunparse(
                (
                    parsed.scheme,
                    parsed.netloc,
                    "/api/3/action/package_show",
                    "",
                    urllib.parse.urlencode({"id": dataset_id}),
                    "",
                )
            )
    return urllib.parse.urlunparse(
        (
            parsed.scheme,
            parsed.netloc,
            "/api/3/action/package_show",
            "",
            urllib.parse.urlencode({"id": "sepa-precios"}),
            "",
        )
    )


def _http_get_bytes(url: str, timeout: float) -> tuple[bytes, str]:
    req = urllib.request.Request(
        url,
        headers={"User-Agent": "erp-mini-sepa-importer/1.0"},
        method="GET",
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            status = getattr(resp, "status", 200)
            if status >= 400:
                raise SepaDownloadError(
                    f"El servidor remoto respondió HTTP {status} al consultar {url}. Usá --zip <ruta-local>."
                )
            content_type = resp.headers.get("Content-Type", "")
            return resp.read(), content_type
    except urllib.error.HTTPError as exc:
        raise SepaDownloadError(
            f"El servidor remoto respondió HTTP {exc.code} al consultar {url}. Usá --zip <ruta-local>."
        ) from exc
    except (urllib.error.URLError, TimeoutError, socket.timeout, OSError) as exc:
        raise SepaDownloadError(
            f"No se pudo conectar o venció el timeout al consultar {url} ({exc}). Usá --zip <ruta-local>."
        ) from exc


def _pick_latest_ckan_zip_url(payload: Any, base_url: str) -> str | None:
    if not isinstance(payload, dict) or not payload.get("success"):
        return None
    result = payload.get("result")
    if not isinstance(result, dict):
        return None
    resources = result.get("resources")
    if not isinstance(resources, list):
        return None

    candidates: list[tuple[str, int, str]] = []
    for idx, res in enumerate(resources):
        if not isinstance(res, dict):
            continue
        raw_url = str(res.get("url") or "").strip()
        if not raw_url:
            continue
        fmt = str(res.get("format") or "").strip().lower()
        path_lower = urllib.parse.urlparse(raw_url).path.lower()
        if fmt == "zip" or path_lower.endswith(".zip"):
            ts_key = str(res.get("last_modified") or res.get("created") or "")
            abs_url = urllib.parse.urljoin(base_url, raw_url)
            candidates.append((ts_key, idx, abs_url))

    if not candidates:
        return None
    candidates.sort(key=lambda item: (item[0], item[1]))
    return candidates[-1][2]


def _pick_html_zip_url(html_text: str, base_url: str) -> str | None:
    parser = _ZipLinkParser()
    parser.feed(html_text)
    if not parser.links:
        return None
    return urllib.parse.urljoin(base_url, parser.links[-1])


def discover_latest_sepa_zip_url(
    dataset_url: str = DEFAULT_SEPA_DATASET_URL,
    timeout: float = DEFAULT_DOWNLOAD_TIMEOUT,
) -> tuple[str, str]:
    """Descubre el último recurso .zip vía CKAN package_show, con fallback a HTML.

    Retorna `(zip_url, source_kind)` donde `source_kind` es `"ckan"` o `"html"`.
    """
    ckan_url = _derive_ckan_package_show_url(dataset_url)
    ckan_err: str | None = None

    try:
        raw_ckan, _ = _http_get_bytes(ckan_url, timeout=timeout)
        payload = json.loads(raw_ckan.decode("utf-8", errors="replace"))
        zip_url = _pick_latest_ckan_zip_url(payload, ckan_url)
        if zip_url:
            return zip_url, "ckan"
        ckan_err = "la respuesta CKAN no contiene recursos .zip válidos"
    except SepaDownloadError as exc:
        ckan_err = str(exc)
    except (json.JSONDecodeError, ValueError) as exc:
        ckan_err = f"JSON CKAN inválido ({exc})"

    # Fallback a parsing HTML de enlaces .zip en dataset_url
    try:
        raw_html, _ = _http_get_bytes(dataset_url, timeout=timeout)
        html_text = raw_html.decode("utf-8", errors="replace")
        zip_url = _pick_html_zip_url(html_text, dataset_url)
        if zip_url:
            return zip_url, "html"
        raise SepaDownloadError(
            f"No se encontró ningún enlace .zip en {dataset_url} (CKAN previo: {ckan_err}). "
            "Usá --zip <ruta-local>."
        )
    except SepaDownloadError as exc:
        raise SepaDownloadError(
            f"Falló la autodescarga SEPA desde {dataset_url} (CKAN: {ckan_err}; HTML: {exc}). "
            "Usá --zip <ruta-local>."
        ) from exc


def _safe_zip_filename(zip_url: str, filename_hint: str | None = None) -> str:
    candidate = filename_hint or Path(urllib.parse.urlparse(zip_url).path).name
    candidate = candidate.strip()
    if not candidate or candidate in (".", ".."):
        candidate = "sepa_latest.zip"
    # Limpiar caracteres inválidos para nombre de archivo multiplataforma
    candidate = re.sub(r"[^A-Za-z0-9._-]", "_", candidate)
    if not candidate.lower().endswith(".zip"):
        candidate = f"{candidate}.zip"
    return candidate


def download_sepa_zip_atomic(
    zip_url: str,
    download_dir: Path,
    timeout: float = DEFAULT_DOWNLOAD_TIMEOUT,
    filename_hint: str | None = None,
) -> Path:
    """Descarga un ZIP por streaming a .part, valida integridad y hace os.replace atómico."""
    download_dir.mkdir(parents=True, exist_ok=True)
    filename = _safe_zip_filename(zip_url, filename_hint)
    dest_path = download_dir / filename
    part_path = download_dir / f"{filename}.part"

    if part_path.exists():
        try:
            part_path.unlink()
        except OSError:
            pass

    req = urllib.request.Request(
        zip_url,
        headers={"User-Agent": "erp-mini-sepa-importer/1.0"},
        method="GET",
    )
    total_bytes = 0
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            status = getattr(resp, "status", 200)
            if status >= 400:
                raise SepaDownloadError(
                    f"La descarga de {zip_url} devolvió HTTP {status}. Usá --zip <ruta-local>."
                )
            with open(part_path, "wb") as out:
                while True:
                    chunk = resp.read(DOWNLOAD_CHUNK_BYTES)
                    if not chunk:
                        break
                    out.write(chunk)
                    total_bytes += len(chunk)
                out.flush()
                os.fsync(out.fileno())

        if total_bytes <= 0:
            raise SepaDownloadError(
                f"El archivo descargado desde {zip_url} está vacío (0 bytes). Usá --zip <ruta-local>."
            )
        if not zipfile.is_zipfile(part_path):
            raise SepaDownloadError(
                f"El archivo descargado desde {zip_url} no es un ZIP válido o está corrupto. "
                "Usá --zip <ruta-local>."
            )

        os.replace(part_path, dest_path)
        return dest_path
    except SepaDownloadError:
        if part_path.exists():
            try:
                part_path.unlink()
            except OSError:
                pass
        raise
    except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError, socket.timeout, OSError) as exc:
        if part_path.exists():
            try:
                part_path.unlink()
            except OSError:
                pass
        raise SepaDownloadError(
            f"Error durante la descarga atómica desde {zip_url} ({exc}). Usá --zip <ruta-local>."
        ) from exc


def resolve_sepa_zip(
    zip_arg: str | None,
    auto_download: bool,
    download_dir: Path,
    dataset_url: str,
    timeout: float,
    fallback_local: str | None = None,
) -> Path:
    """Resuelve la ruta del archivo ZIP local o autodescargado de forma segura."""
    if zip_arg:
        p = Path(zip_arg).expanduser().resolve()
        if not p.is_file():
            raise SepaDownloadError(f"No existe el archivo ZIP indicado en --zip: {p}")
        return p

    if not auto_download:
        raise SepaDownloadError(
            "Debés indicar --zip <ruta-local> o habilitar --auto-download."
        )

    try:
        zip_url, source_kind = discover_latest_sepa_zip_url(
            dataset_url=dataset_url,
            timeout=timeout,
        )
        print(f"[download] Último recurso SEPA detectado ({source_kind}): {zip_url}")
        downloaded = download_sepa_zip_atomic(
            zip_url=zip_url,
            download_dir=download_dir,
            timeout=timeout,
        )
        print(f"[download] Descarga validada y guardada en: {downloaded}")
        return downloaded.resolve()
    except SepaDownloadError as exc:
        if fallback_local:
            fb = Path(fallback_local).expanduser().resolve()
            if fb.is_file() and zipfile.is_zipfile(fb):
                print(
                    f"[aviso] Autodescarga fallida ({exc}). Usando --fallback-local: {fb}",
                    file=sys.stderr,
                )
                return fb
            raise SepaDownloadError(
                f"{exc} Además, --fallback-local no apunta a un ZIP válido: {fb}"
            ) from exc
        raise


def _extract_from_zip_handle(
    zf: zipfile.ZipFile,
    scope: str,
) -> tuple[dict[str, tuple[str, str]], dict[tuple[str, str], tuple[str, str | None, str, Counter[int]]]]:
    comercios: dict[str, tuple[str, str]] = {}
    productos: dict[tuple[str, str], list[Any]] = {}
    id_comercio_fallback = "0"

    names = zf.namelist()
    comercio_files = [n for n in names if n.lower().endswith("comercio.csv")]
    for cname in comercio_files:
        with zf.open(cname) as cf:
            lines = cf.read().decode("utf-8-sig", errors="replace").splitlines()
            if len(lines) >= 2:
                parts = lines[1].split("|")
                if len(parts) >= 5:
                    id_comercio_fallback = clean_text(parts[0]) or id_comercio_fallback
                    cuit = normalize_cuit(parts[2])
                    razon = clean_text(parts[3])
                    bandera = clean_text(parts[4])
                    if cuit and razon:
                        comercios[cuit] = (razon, bandera)

    prod_files = [n for n in names if n.lower().endswith("productos.csv")]
    for pname in prod_files:
        with zf.open(pname) as pf:
            header_seen = False
            for raw_line in pf:
                line = raw_line.decode("utf-8-sig", errors="replace").strip()
                if not line:
                    continue
                if not header_seen:
                    header_seen = True
                    if line.lower().startswith("id_comercio|"):
                        continue
                if line.startswith("Ultima actualizacion"):
                    continue

                parts = line.split("|")
                if len(parts) < 10:
                    continue

                id_com = clean_text(parts[0]) or id_comercio_fallback
                id_prod = clean_text(parts[3])
                if not id_prod:
                    continue

                is_ean = parts[4].strip() == "1"
                if is_ean and len(id_prod) == 13 and id_prod.isdigit():
                    tipo_codigo = "EAN13"
                    codigo = id_prod
                elif scope == "all":
                    tipo_codigo = "OTRO"
                    codigo = f"SEPA-{id_com}-{id_prod}".upper()[:64]
                else:
                    continue

                cents = parse_price_centavos(parts[9])
                if cents is None:
                    continue

                nombre = clean_text(parts[5])
                if not nombre:
                    continue

                unidad = normalize_unidad(parts[7])
                marca = normalize_marca(parts[8])

                key = (codigo, tipo_codigo)
                entry = productos.get(key)
                if entry is None:
                    productos[key] = [nombre, marca, unidad, Counter({cents: 1})]
                else:
                    if len(nombre) > len(entry[0]):
                        entry[0] = nombre
                    if entry[1] is None and marca is not None:
                        entry[1] = marca
                    if entry[2] == "UN" and unidad != "UN":
                        entry[2] = unidad
                    entry[3][cents] += 1

    compact = {k: (v[0], v[1], v[2], v[3]) for k, v in productos.items()}
    return comercios, compact


def _worker_inner_zip(args: tuple[str, str, str]) -> tuple[
    str,
    dict[str, tuple[str, str]],
    dict[tuple[str, str], tuple[str, str | None, str, Counter[int]]],
]:
    outer_zip_path, inner_name, scope = args
    with zipfile.ZipFile(outer_zip_path, "r") as outer:
        data = outer.read(inner_name)
    with zipfile.ZipFile(io.BytesIO(data), "r") as inner:
        comercios, productos = _extract_from_zip_handle(inner, scope)
    return inner_name, comercios, productos


def _counter_stats(counts: Counter[int]) -> tuple[int, int, int, int, int]:
    """Calcula (median, min, max, avg, muestras) exactos en centavos."""
    total_n = sum(counts.values())
    sorted_items = sorted(counts.items())
    min_c = sorted_items[0][0]
    max_c = sorted_items[-1][0]

    total_sum = sum(price * cnt for price, cnt in sorted_items)
    avg_c = int((Decimal(total_sum) / Decimal(total_n)).quantize(Decimal("1"), rounding=ROUND_HALF_UP))

    mid_lo = (total_n - 1) // 2
    mid_hi = total_n // 2
    acc = 0
    val_lo = sorted_items[0][0]
    val_hi = sorted_items[0][0]
    found_lo = False
    for price, cnt in sorted_items:
        acc += cnt
        if not found_lo and acc > mid_lo:
            val_lo = price
            found_lo = True
        if acc > mid_hi:
            val_hi = price
            break
    if val_lo == val_hi:
        med_c = val_lo
    else:
        med_c = int(
            ((Decimal(val_lo) + Decimal(val_hi)) / Decimal(2)).quantize(
                Decimal("1"), rounding=ROUND_HALF_UP
            )
        )
    return med_c, min_c, max_c, avg_c, total_n


def init_cache_schema(conn: sqlite3.Connection) -> None:
    conn.executescript(
        """
        CREATE TABLE IF NOT EXISTS meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS comercios (
            cuit TEXT PRIMARY KEY,
            razon_social TEXT NOT NULL,
            bandera TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS productos (
            codigo TEXT PRIMARY KEY,
            tipo_codigo TEXT NOT NULL,
            nombre TEXT NOT NULL,
            marca TEXT,
            unidad_medida TEXT NOT NULL,
            precio_median_centavos INTEGER NOT NULL,
            precio_min_centavos INTEGER NOT NULL,
            precio_max_centavos INTEGER NOT NULL,
            precio_avg_centavos INTEGER NOT NULL,
            muestras INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS lotes_enviados (
            idempotency_key TEXT PRIMARY KEY,
            target_url TEXT NOT NULL,
            modo TEXT NOT NULL,
            batch_index INTEGER NOT NULL,
            total_filas INTEGER NOT NULL,
            resumen_json TEXT NOT NULL,
            enviado_ts INTEGER NOT NULL
        );
        """
    )


def build_or_load_cache(
    zip_path: Path,
    cache_dir: Path,
    scope: str,
    workers: int,
    rebuild: bool,
) -> tuple[Path, str]:
    fingerprint = compute_zip_fingerprint(zip_path)
    cache_dir.mkdir(parents=True, exist_ok=True)
    db_path = cache_dir / f"sepa_{fingerprint}_{scope}.sqlite"

    if db_path.exists() and not rebuild:
        conn = sqlite3.connect(db_path)
        try:
            init_cache_schema(conn)
            row = conn.execute("SELECT value FROM meta WHERE key = 'completed'").fetchone()
            if row and row[0] == "1":
                return db_path, fingerprint
        finally:
            conn.close()

    if db_path.exists():
        for ext in ("", "-wal", "-shm"):
            p = Path(str(db_path) + ext)
            if p.exists():
                p.unlink()

    t0 = time.perf_counter()
    print(f"[cache] Analizando {zip_path.name} (scope={scope}, workers={workers})...")

    merged_comercios: dict[str, tuple[str, str]] = {}
    merged_productos: dict[tuple[str, str], list[Any]] = {}

    with zipfile.ZipFile(zip_path, "r") as outer:
        inner_zips = sorted(n for n in outer.namelist() if n.lower().endswith(".zip"))
        has_direct_csv = any(n.lower().endswith("productos.csv") for n in outer.namelist())

        if inner_zips:
            tasks = [(str(zip_path), name, scope) for name in inner_zips]
            effective_workers = max(1, min(workers, len(tasks)))
            with concurrent.futures.ProcessPoolExecutor(max_workers=effective_workers) as pool:
                done = 0
                for inner_name, coms, prods in pool.map(_worker_inner_zip, tasks):
                    done += 1
                    merged_comercios.update(coms)
                    for key, (nombre, marca, unidad, counts) in prods.items():
                        cur = merged_productos.get(key)
                        if cur is None:
                            merged_productos[key] = [nombre, marca, unidad, counts]
                        else:
                            if len(nombre) > len(cur[0]):
                                cur[0] = nombre
                            if cur[1] is None and marca is not None:
                                cur[1] = marca
                            if cur[2] == "UN" and unidad != "UN":
                                cur[2] = unidad
                            cur[3].update(counts)
                    short = inner_name.rsplit("/", 1)[-1]
                    print(f"[cache]   ({done}/{len(tasks)}) {short} -> acumulado {len(merged_productos):,} productos")
        elif has_direct_csv:
            merged_comercios, raw_prods = _extract_from_zip_handle(outer, scope)
            for k, v in raw_prods.items():
                merged_productos[k] = list(v)
        else:
            raise RuntimeError(f"El archivo {zip_path} no contiene zips internos ni productos.csv")

    print(f"[cache] Guardando {len(merged_productos):,} productos únicos en {db_path.name}...")
    conn = sqlite3.connect(db_path)
    try:
        conn.execute("PRAGMA journal_mode=WAL;")
        conn.execute("PRAGMA synchronous=OFF;")
        conn.execute("PRAGMA temp_store=MEMORY;")
        init_cache_schema(conn)

        conn.executemany(
            "INSERT OR REPLACE INTO comercios (cuit, razon_social, bandera) VALUES (?, ?, ?)",
            [(cuit, rs, band) for cuit, (rs, band) in sorted(merged_comercios.items())],
        )

        rows = []
        for (codigo, tipo_codigo), (nombre, marca, unidad, counts) in sorted(merged_productos.items()):
            med_c, min_c, max_c, avg_c, muestras = _counter_stats(counts)
            rows.append(
                (codigo, tipo_codigo, nombre, marca, unidad, med_c, min_c, max_c, avg_c, muestras)
            )

        conn.executemany(
            """
            INSERT OR REPLACE INTO productos (
                codigo, tipo_codigo, nombre, marca, unidad_medida,
                precio_median_centavos, precio_min_centavos,
                precio_max_centavos, precio_avg_centavos, muestras
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            rows,
        )
        conn.executemany(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)",
            [
                ("fingerprint", fingerprint),
                ("zip_name", zip_path.name),
                ("scope", scope),
                ("created_ts", str(int(time.time()))),
                ("completed", "1"),
            ],
        )
        conn.commit()
        conn.execute("PRAGMA synchronous=NORMAL;")
    finally:
        conn.close()

    elapsed = time.perf_counter() - t0
    print(f"[cache] Listo en {elapsed:.2f}s -> {db_path}")
    return db_path, fingerprint


def print_cache_summary(db_path: Path) -> None:
    conn = sqlite3.connect(db_path)
    try:
        prods = conn.execute("SELECT COUNT(*) FROM productos").fetchone()[0]
        ean13 = conn.execute("SELECT COUNT(*) FROM productos WHERE tipo_codigo = 'EAN13'").fetchone()[0]
        otros = conn.execute("SELECT COUNT(*) FROM productos WHERE tipo_codigo != 'EAN13'").fetchone()[0]
        marcas = conn.execute("SELECT COUNT(DISTINCT marca) FROM productos WHERE marca IS NOT NULL").fetchone()[0]
        coms = conn.execute("SELECT COUNT(*) FROM comercios").fetchone()[0]
        sent = conn.execute("SELECT COUNT(*) FROM lotes_enviados").fetchone()[0]
        print(
            f"[resumen] Cache: {db_path.name} | Productos: {prods:,} (EAN13={ean13:,}, OTRO={otros:,}) | "
            f"Marcas: {marcas:,} | Comercios/CUIT: {coms:,} | Lotes ya enviados: {sent:,}"
        )
    finally:
        conn.close()


class PersistentHttpClient:
    """Cliente HTTP/HTTPS con Keep-Alive y reconexión automática."""

    def __init__(self, base_url: str, token: str, timeout: float = 60.0) -> None:
        parsed = urllib.parse.urlparse(base_url.rstrip("/"))
        if parsed.scheme not in ("http", "https") or not parsed.netloc:
            raise ValueError(f"URL inválida: {base_url}")
        self.scheme = parsed.scheme
        self.host = parsed.hostname or "127.0.0.1"
        self.port = parsed.port or (443 if self.scheme == "https" else 80)
        self.base_path = parsed.path.rstrip("/")
        self.token = token
        self.timeout = timeout
        self._conn: http.client.HTTPConnection | None = None

    def _ensure_conn(self) -> http.client.HTTPConnection:
        if self._conn is None:
            if self.scheme == "https":
                self._conn = http.client.HTTPSConnection(self.host, self.port, timeout=self.timeout)
            else:
                self._conn = http.client.HTTPConnection(self.host, self.port, timeout=self.timeout)
        return self._conn

    def close(self) -> None:
        if self._conn is not None:
            try:
                self._conn.close()
            except Exception:
                pass
            self._conn = None

    def post_json(
        self,
        path: str,
        body_bytes: bytes,
        extra_headers: dict[str, str] | None = None,
    ) -> tuple[int, dict[str, Any] | str]:
        full_path = f"{self.base_path}{path}"
        headers = {
            "Authorization": f"Bearer {self.token}",
            "Content-Type": "application/json",
            "Connection": "keep-alive",
        }
        if extra_headers:
            headers.update(extra_headers)

        last_err: Exception | None = None
        for attempt in range(3):
            conn = self._ensure_conn()
            try:
                conn.request("POST", full_path, body=body_bytes, headers=headers)
                resp = conn.getresponse()
                raw = resp.read()
                text = raw.decode("utf-8", errors="replace")
                try:
                    data: dict[str, Any] | str = json.loads(text)
                except json.JSONDecodeError:
                    data = text
                return resp.status, data
            except (http.client.HTTPException, OSError) as exc:
                last_err = exc
                self.close()
                time.sleep(0.2 * (attempt + 1))
        raise RuntimeError(
            redact_secrets(
                f"Error de conexión HTTP hacia {self.host}:{self.port}{full_path}: {last_err}",
                self.token,
            )
        )


def build_batches(
    conn: sqlite3.Connection,
    price_strategy: str,
    batch_size: int,
    with_proveedores: bool,
) -> list[tuple[str, dict[str, Any]]]:
    batches: list[tuple[str, dict[str, Any]]] = []

    if with_proveedores:
        coms = conn.execute("SELECT cuit, razon_social FROM comercios ORDER BY cuit").fetchall()
        cur_provs: list[dict[str, Any]] = []
        for cuit, razon in coms:
            cur_provs.append({"razon_social": razon, "cuit": cuit, "activo": True})
            if len(cur_provs) >= batch_size:
                batches.append(("proveedores", {"proveedores": cur_provs}))
                cur_provs = []
        if cur_provs:
            batches.append(("proveedores", {"proveedores": cur_provs}))

    price_col = {
        "median": "precio_median_centavos",
        "min": "precio_min_centavos",
        "max": "precio_max_centavos",
        "avg": "precio_avg_centavos",
    }[price_strategy]

    cursor = conn.execute(
        f"""
        SELECT codigo, tipo_codigo, nombre, marca, unidad_medida, {price_col}
        FROM productos
        ORDER BY codigo
        """
    )

    cur_items: list[dict[str, Any]] = []
    approx_bytes = 256

    for codigo, tipo_codigo, nombre, marca, unidad, precio_cents in cursor:
        item: dict[str, Any] = {
            "codigo": codigo,
            "tipo_codigo": tipo_codigo,
            "nombre": nombre,
            "unidad_medida": unidad,
            "precio_venta_centavos": int(precio_cents),
            "calcular_precio_desde_costo": False,
            "activo": True,
        }
        if marca:
            marca_clean = sanitize_marca_sqlite(marca)
            if marca_clean and marca_clean.upper() not in INVALID_MARCAS:
                item["marca"] = marca_clean

        item_bytes = len(json.dumps(item, ensure_ascii=False, separators=(",", ":")).encode("utf-8")) + 2
        if cur_items and (len(cur_items) >= batch_size or approx_bytes + item_bytes > MAX_JSON_BYTES):
            batches.append(("productos", {"productos": cur_items}))
            cur_items = []
            approx_bytes = 256

        cur_items.append(item)
        approx_bytes += item_bytes

    if cur_items:
        batches.append(("productos", {"productos": cur_items}))

    return batches


def send_rest_batch(
    client: PersistentHttpClient,
    payload: dict[str, Any],
    idempotency_key: str,
) -> tuple[int, dict[str, Any] | str]:
    body_bytes = json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    for retry in range(5):
        status, data = client.post_json(
            "/api/v1/ingesta/lote",
            body_bytes,
            extra_headers={"Idempotency-Key": idempotency_key},
        )
        if status == 503 and retry < 4:
            wait_s = 0.5 * (2**retry)
            time.sleep(wait_s)
            continue
        return status, data
    return status, data


def send_mcp_batch(
    client: PersistentHttpClient,
    lote_sin_dry_run: dict[str, Any],
    dry_run: bool,
) -> tuple[int, dict[str, Any] | str]:
    sim_rpc = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "ingesta_simular",
            "arguments": lote_sin_dry_run,
        },
    }
    status, data = client.post_json(
        "/mcp",
        json.dumps(sim_rpc, ensure_ascii=False, separators=(",", ":")).encode("utf-8"),
    )
    if status >= 400 or not isinstance(data, dict):
        return status, data
    if "error" in data:
        return 422, data
    res = data.get("result", {})
    if res.get("isError"):
        return 422, res.get("structuredContent", res)

    sc = res.get("structuredContent", {})
    if dry_run or sc.get("idempotente"):
        return 200, {
            "idempotency_key": sc.get("idempotency_key"),
            "dry_run": dry_run,
            "idempotente": bool(sc.get("idempotente")),
            "modo": sc.get("modo"),
            "resumen": sc.get("impacto", {}).get("resumen", {}),
        }

    conf_token = sc.get("confirmation_token")
    if not conf_token:
        return 500, {"error": "MCP ingesta_simular no devolvió confirmation_token"}

    conf_rpc = {
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "ingesta_confirmar",
            "arguments": {
                "confirmation_token": conf_token,
                "lote": lote_sin_dry_run,
            },
        },
    }
    status2, data2 = client.post_json(
        "/mcp",
        json.dumps(conf_rpc, ensure_ascii=False, separators=(",", ":")).encode("utf-8"),
    )
    if status2 >= 400 or not isinstance(data2, dict):
        return status2, data2
    res2 = data2.get("result", {})
    if res2.get("isError"):
        return 422, res2.get("structuredContent", res2)
    return 201, res2.get("structuredContent", res2)


def upload_batches(
    db_path: Path,
    fingerprint: str,
    args: argparse.Namespace,
) -> int:
    conn = sqlite3.connect(db_path)
    conn.execute("PRAGMA synchronous=NORMAL;")
    try:
        batches = build_batches(conn, args.price_strategy, args.batch_size, args.with_proveedores)
        if args.limit_batches is not None and args.limit_batches > 0:
            batches = batches[: args.limit_batches]

        total_batches = len(batches)
        if total_batches == 0:
            print("[ingesta] No hay filas para enviar.")
            return 0

        sent_keys: set[str] = set()
        if not args.dry_run:
            rows = conn.execute(
                "SELECT idempotency_key FROM lotes_enviados WHERE target_url = ? AND modo = ?",
                (args.url.rstrip("/"), args.modo),
            ).fetchall()
            sent_keys = {r[0] for r in rows}

        client = PersistentHttpClient(args.url, args.token)
        logs_dir = Path(args.cache_dir).parent / "logs"

        totals = defaultdict(int)
        skipped = 0
        t0 = time.perf_counter()

        try:
            for idx, (kind, entity_body) in enumerate(batches, start=1):
                filas = len(entity_body.get("productos", [])) + len(entity_body.get("proveedores", []))
                seed_obj = {
                    "fp": fingerprint,
                    "modo": args.modo,
                    "transport": args.transport,
                    "kind": kind,
                    "body": entity_body,
                }
                seed_str = json.dumps(seed_obj, sort_keys=True, separators=(",", ":"))
                idem_key = deterministic_uuid_v4(seed_str)

                if not args.dry_run and idem_key in sent_keys:
                    skipped += 1
                    totals["filas_omitidas_resume"] += filas
                    continue

                lote_base: dict[str, Any] = {
                    "idempotency_key": idem_key,
                    "modo": args.modo,
                    **entity_body,
                }

                if args.transport == "rest":
                    lote_rest = {**lote_base, "dry_run": args.dry_run}
                    status, resp = send_rest_batch(client, lote_rest, idem_key)
                else:
                    status, resp = send_mcp_batch(client, lote_base, args.dry_run)

                if status in (200, 201) and isinstance(resp, dict):
                    resumen = resp.get("resumen", {})
                    for ent in ("categorias", "proveedores", "clientes", "productos"):
                        ent_res = resumen.get(ent, {})
                        totals[f"{ent}_creados"] += int(ent_res.get("creados", 0))
                        totals[f"{ent}_actualizados"] += int(ent_res.get("actualizados", 0))
                        totals[f"{ent}_sin_cambios"] += int(ent_res.get("sin_cambios", 0))

                    if not args.dry_run:
                        conn.execute(
                            """
                            INSERT OR REPLACE INTO lotes_enviados (
                                idempotency_key, target_url, modo, batch_index,
                                total_filas, resumen_json, enviado_ts
                            ) VALUES (?, ?, ?, ?, ?, ?, ?)
                            """,
                            (
                                idem_key,
                                args.url.rstrip("/"),
                                args.modo,
                                idx,
                                filas,
                                json.dumps(resumen, separators=(",", ":")),
                                int(time.time()),
                            ),
                        )
                        conn.commit()

                    elapsed = max(0.001, time.perf_counter() - t0)
                    done_rows = (
                        totals["productos_creados"]
                        + totals["productos_actualizados"]
                        + totals["productos_sin_cambios"]
                    )
                    rate = done_rows / elapsed
                    tag = "DRY-RUN" if args.dry_run else ("IDEMP" if resp.get("idempotente") else "OK")
                    print(
                        f"[{tag}] Lote {idx}/{total_batches} ({kind}, {filas} filas) | "
                        f"prod +{totals['productos_creados']:,} ~{totals['productos_actualizados']:,} ={totals['productos_sin_cambios']:,} "
                        f"({rate:,.0f} prod/s)"
                    )
                else:
                    print(f"\n[ERROR] Lote {idx}/{total_batches} falló con HTTP {status}", file=sys.stderr)
                    if status in (401, 403):
                        print(
                            "Token inválido o sin permisos ADMIN. Generá uno con:\n"
                            "  cargo run -- token create --nombre sepa-import",
                            file=sys.stderr,
                        )
                    else:
                        logs_dir.mkdir(parents=True, exist_ok=True)
                        fail_file = logs_dir / f"failed_batch_{idx}.json"
                        sanitized_payload = sanitize_for_log(
                            {"status": status, "lote": lote_base, "response": resp},
                            args.token,
                        )
                        fail_file.write_text(
                            json.dumps(sanitized_payload, ensure_ascii=False, indent=2),
                            encoding="utf-8",
                        )
                        print(f"Detalle guardado en: {fail_file}", file=sys.stderr)
                        if isinstance(resp, dict):
                            errs = resp.get("errores", [])
                            for e in errs[:10]:
                                print(
                                    f"  - {redact_secrets(str(e), args.token)}",
                                    file=sys.stderr,
                                )
                    return 1
        finally:
            client.close()

        elapsed_total = time.perf_counter() - t0
        print(
            f"\n[fin] Completado en {elapsed_total:.2f}s | Lotes totales: {total_batches} "
            f"(resume omitidos: {skipped}) | Productos: creados={totals['productos_creados']:,}, "
            f"actualizados={totals['productos_actualizados']:,}, sin_cambios={totals['productos_sin_cambios']:,} | "
            f"Categorías creadas={totals['categorias_creados']:,} | Proveedores creados={totals['proveedores_creados']:,}"
        )
        return 0
    finally:
        conn.close()


def default_config_dict() -> dict[str, Any]:
    return {
        "url": "http://127.0.0.1:3000",
        "token": "",
        "modo": "upsert",
        "price_strategy": "median",
        "scope": "ean13",
        "with_proveedores": False,
        "batch_size": 1000,
        "workers": min(os.cpu_count() or 4, 8),
        "transport": "rest",
        "dry_run": False,
        "cache_dir": ".sepa-import/cache",
        "auto_download": False,
        "download_dir": DEFAULT_DOWNLOAD_DIR,
        "dataset_url": DEFAULT_SEPA_DATASET_URL,
        "download_timeout": DEFAULT_DOWNLOAD_TIMEOUT,
    }


def load_or_init_config(config_path: Path) -> dict[str, Any]:
    defaults = default_config_dict()
    if not config_path.exists():
        config_path.parent.mkdir(parents=True, exist_ok=True)
        config_path.write_text(
            json.dumps(defaults, ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
        )
        print(f"[config] Se creó la plantilla de configuración en: {config_path}")
        return defaults

    try:
        raw = json.loads(config_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise RuntimeError(f"No se pudo leer {config_path}: {exc}") from exc

    if not isinstance(raw, dict):
        raise RuntimeError(f"{config_path} debe contener un objeto JSON.")

    merged = dict(defaults)
    for k, v in raw.items():
        if v is not None:
            merged[k] = v
    return merged


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    p = argparse.ArgumentParser(description="Importador SEPA paralelo para Mini-ERP")
    p.add_argument("--config", default=DEFAULT_CONFIG_PATH, help="Ruta al JSON de configuración")
    p.add_argument("--zip", default=None, help="Ruta al archivo .zip SEPA local")
    p.add_argument(
        "--auto-download",
        action="store_true",
        default=None,
        help="Descargar automáticamente el último ZIP SEPA vía CKAN (con fallback HTML)",
    )
    p.add_argument("--download-dir", default=None, help="Directorio destino para descargas automáticas SEPA")
    p.add_argument("--dataset-url", default=None, help="URL del dataset SEPA (default datos.produccion.gob.ar)")
    p.add_argument("--fallback-local", default=None, help="ZIP local de respaldo si falla --auto-download")
    p.add_argument("--download-timeout", type=float, default=None, help="Timeout en segundos para autodescarga HTTP")
    p.add_argument("--url", default=None, help="URL base del servidor Mini-ERP")
    p.add_argument("--token", default=None, help="API token Bearer ADMIN")
    p.add_argument("--modo", choices=["upsert", "crear_solo"], default=None, help="Modo de ingesta")
    p.add_argument(
        "--price-strategy",
        choices=["median", "min", "avg", "max"],
        default=None,
        help="Estrategia de precio entre sucursales",
    )
    p.add_argument("--scope", choices=["ean13", "all"], default=None, help="ean13 o all (incluye códigos internos SEPA)")
    p.add_argument("--with-proveedores", action="store_true", default=None, help="Importar también comercios como proveedores")
    p.add_argument("--batch-size", type=int, default=None, help="Filas máximas por lote (1..1000)")
    p.add_argument("--workers", type=int, default=None, help="Workers paralelos para lectura de ZIP")
    p.add_argument("--cache-dir", default=None, help="Directorio del cache SQLite auxiliar")
    p.add_argument("--rebuild-cache", action="store_true", help="Reconstruir cache SQLite ignorando el existente")
    p.add_argument("--cache-only", action="store_true", help="Solo construir/mostrar cache auxiliar sin subir")
    p.add_argument("--dry-run", action="store_true", default=None, help="Enviar lotes con dry_run=true sin persistir")
    p.add_argument("--transport", choices=["rest", "mcp"], default=None, help="Transporte HTTP: rest (/api/v1/ingesta/lote) o mcp (/mcp)")
    p.add_argument("--limit-batches", type=int, default=None, help="Limitar cantidad de lotes a enviar (pruebas)")
    args = p.parse_args(argv)

    cfg = load_or_init_config(Path(args.config).expanduser())

    def pick(cli_val: Any, cfg_key: str, env_key: str | None = None, fallback: Any = None) -> Any:
        if cli_val is not None:
            return cli_val
        cfg_val = cfg.get(cfg_key)
        if cfg_val is not None and (not isinstance(cfg_val, str) or cfg_val.strip() != ""):
            return cfg_val
        if env_key:
            env_val = os.environ.get(env_key, "").strip()
            if env_val:
                return env_val
        if cfg_val is not None:
            return cfg_val
        return fallback

    args.url = str(pick(args.url, "url", "ERP_URL", "http://127.0.0.1:3000"))
    args.token = str(pick(args.token, "token", "ERP_API_TOKEN", ""))
    args.modo = str(pick(args.modo, "modo", None, "upsert"))
    args.price_strategy = str(pick(args.price_strategy, "price_strategy", None, "median"))
    args.scope = str(pick(args.scope, "scope", None, "ean13"))
    args.with_proveedores = bool(pick(args.with_proveedores, "with_proveedores", None, False))
    args.batch_size = int(pick(args.batch_size, "batch_size", None, 1000))
    args.workers = int(pick(args.workers, "workers", None, min(os.cpu_count() or 4, 8)))
    args.cache_dir = str(pick(args.cache_dir, "cache_dir", None, ".sepa-import/cache"))
    args.dry_run = bool(pick(args.dry_run, "dry_run", None, False))
    args.transport = str(pick(args.transport, "transport", None, "rest"))
    args.auto_download = bool(pick(args.auto_download, "auto_download", None, False))
    args.download_dir = str(pick(args.download_dir, "download_dir", None, DEFAULT_DOWNLOAD_DIR))
    args.dataset_url = str(pick(args.dataset_url, "dataset_url", None, DEFAULT_SEPA_DATASET_URL))
    args.download_timeout = float(pick(args.download_timeout, "download_timeout", None, DEFAULT_DOWNLOAD_TIMEOUT))

    if args.modo not in ("upsert", "crear_solo"):
        p.error(f"modo inválido en config/CLI: {args.modo}")
    if args.price_strategy not in ("median", "min", "avg", "max"):
        p.error(f"price_strategy inválido en config/CLI: {args.price_strategy}")
    if args.scope not in ("ean13", "all"):
        p.error(f"scope inválido en config/CLI: {args.scope}")
    if args.transport not in ("rest", "mcp"):
        p.error(f"transport inválido en config/CLI: {args.transport}")
    if not (1 <= args.batch_size <= MAX_FILAS_LOTE):
        p.error(f"--batch-size debe estar entre 1 y {MAX_FILAS_LOTE}")
    if args.download_timeout <= 0:
        p.error("--download-timeout debe ser mayor que 0")
    return args


def main(argv: list[str] | None = None) -> int:
    try:
        args = parse_args(argv)
    except RuntimeError as exc:
        print(f"[ERROR] {redact_secrets(str(exc))}", file=sys.stderr)
        return 1

    try:
        zip_path = resolve_sepa_zip(
            zip_arg=args.zip,
            auto_download=args.auto_download,
            download_dir=Path(args.download_dir).expanduser(),
            dataset_url=args.dataset_url,
            timeout=args.download_timeout,
            fallback_local=args.fallback_local,
        )
    except SepaDownloadError as exc:
        print(f"[ERROR] {redact_secrets(str(exc), args.token)}", file=sys.stderr)
        return 1

    if not args.cache_only and not args.token.strip():
        print(
            f"[ERROR] Falta 'token' en {args.config} (o --token / ERP_API_TOKEN).\n"
            f"Completá \"token\" en {args.config}. Podés generar uno con:\n"
            "  cargo run -- token create --nombre sepa-import",
            file=sys.stderr,
        )
        return 1

    cache_dir = Path(args.cache_dir)
    db_path, fingerprint = build_or_load_cache(
        zip_path=zip_path,
        cache_dir=cache_dir,
        scope=args.scope,
        workers=max(1, args.workers),
        rebuild=args.rebuild_cache,
    )
    print_cache_summary(db_path)

    if args.cache_only:
        return 0

    return upload_batches(db_path, fingerprint, args)


if __name__ == "__main__":
    sys.exit(main())
