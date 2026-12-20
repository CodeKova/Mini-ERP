#!/usr/bin/env python3
"""Tests unitarios offline deterministas para scripts/sepa/sepa_importer.py."""

from __future__ import annotations

import http.server
import io
import json
import sys
import tempfile
import threading
import time
import unittest
import zipfile
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "scripts" / "sepa"))

import sepa_importer  # noqa: E402


def build_valid_zip_bytes(marker: str = "producto-ok") -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr(
            "comercio.csv",
            "id_comercio|id_bandera|comercio_cuit|comercio_razon_social|comercio_bandera_nombre\n"
            "1|1|30-12345678-9|Comercio Test S.A.|Test\n",
        )
        zf.writestr(
            "productos.csv",
            "id_comercio|id_bandera|id_sucursal|id_producto|productos_ean|productos_descripcion|"
            "productos_cantidad_presentacion|productos_unidad_medida_presentacion|productos_marca|"
            "productos_precio_lista\n"
            f"1|1|1|7790001000019|1|{marker}|1|UN|DOÑA ÁGUEDA ÉLITE|1250.55\n",
        )
    return buf.getvalue()


class _MockSepaServer:
    """Servidor HTTP local efímero para simular CKAN, HTML y descargas ZIP."""

    def __init__(self, routes: dict[str, tuple[int, str, bytes]], delay_paths: dict[str, float] | None = None):
        self.routes = routes
        self.delay_paths = delay_paths or {}
        routes_ref = self.routes
        delay_ref = self.delay_paths

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self) -> None:  # noqa: N802
                delay = delay_ref.get(self.path, 0.0)
                if delay > 0:
                    time.sleep(delay)
                entry = routes_ref.get(self.path)
                if entry is None:
                    self.send_response(404)
                    self.end_headers()
                    return
                status, content_type, body = entry
                self.send_response(status)
                self.send_header("Content-Type", content_type)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                try:
                    self.wfile.write(body)
                except (BrokenPipeError, ConnectionAbortedError, ConnectionResetError, OSError):
                    pass

            def log_message(self, format: str, *args: object) -> None:  # noqa: A002
                return

        self._server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.port = self._server.server_address[1]
        self.base_url = f"http://127.0.0.1:{self.port}"
        self._thread = threading.Thread(target=self._server.serve_forever, daemon=True)

    def __enter__(self) -> _MockSepaServer:
        self._thread.start()
        return self

    def __exit__(self, exc_type: object, exc: object, tb: object) -> None:
        self._server.shutdown()
        self._server.server_close()
        self._thread.join(timeout=2)


class TestSepaImporter(unittest.TestCase):
    def test_ckan_discovery_and_atomic_download(self) -> None:
        zip_bytes = build_valid_zip_bytes("ckan-ok")
        ckan_payload = {
            "success": True,
            "result": {
                "resources": [
                    {
                        "format": "ZIP",
                        "url": "/files/sepa_2026_old.zip",
                        "last_modified": "2026-01-01T00:00:00",
                    },
                    {
                        "format": "ZIP",
                        "url": "/files/sepa_2026_latest.zip",
                        "last_modified": "2026-12-20T10:00:00",
                    },
                ]
            },
        }
        routes = {
            "/api/3/action/package_show?id=sepa-precios": (
                200,
                "application/json",
                json.dumps(ckan_payload).encode("utf-8"),
            ),
            "/files/sepa_2026_latest.zip": (200, "application/zip", zip_bytes),
        }

        with _MockSepaServer(routes) as srv, tempfile.TemporaryDirectory() as tmp:
            dl_dir = Path(tmp) / "downloads"
            dataset_url = f"{srv.base_url}/dataset/sepa-precios"
            zip_url, source = sepa_importer.discover_latest_sepa_zip_url(dataset_url, timeout=5)
            self.assertEqual(source, "ckan")
            self.assertTrue(zip_url.endswith("/files/sepa_2026_latest.zip"))

            out_path = sepa_importer.download_sepa_zip_atomic(zip_url, dl_dir, timeout=5)
            self.assertTrue(out_path.is_file())
            self.assertEqual(out_path.name, "sepa_2026_latest.zip")
            self.assertTrue(zipfile.is_zipfile(out_path))
            self.assertFalse((dl_dir / "sepa_2026_latest.zip.part").exists())
            self.assertEqual(out_path.read_bytes(), zip_bytes)

    def test_html_fallback_when_ckan_fails(self) -> None:
        zip_bytes = build_valid_zip_bytes("html-fallback")
        html_body = (
            "<html><body>"
            '<a href="/descargas/sepa_lunes.zip">Lunes</a>'
            '<a href="/descargas/sepa_martes.zip">Martes</a>'
            "</body></html>"
        ).encode("utf-8")
        routes = {
            "/api/3/action/package_show?id=sepa-precios": (200, "application/json", b"{json-roto"),
            "/dataset/sepa-precios": (200, "text/html", html_body),
            "/descargas/sepa_martes.zip": (200, "application/zip", zip_bytes),
        }

        with _MockSepaServer(routes) as srv, tempfile.TemporaryDirectory() as tmp:
            dl_dir = Path(tmp) / "downloads"
            dataset_url = f"{srv.base_url}/dataset/sepa-precios"
            zip_url, source = sepa_importer.discover_latest_sepa_zip_url(dataset_url, timeout=5)
            self.assertEqual(source, "html")
            self.assertTrue(zip_url.endswith("/descargas/sepa_martes.zip"))

            out_path = sepa_importer.download_sepa_zip_atomic(zip_url, dl_dir, timeout=5)
            self.assertTrue(zipfile.is_zipfile(out_path))
            self.assertFalse(list(dl_dir.glob("*.part")))

    def test_corrupt_zip_rejected_without_overwriting_previous_valid_zip(self) -> None:
        valid_bytes = build_valid_zip_bytes("previo-valido")
        corrupt_bytes = b"NO_ES_UN_ZIP_VALIDO_12345"
        routes = {
            "/files/sepa_latest.zip": (200, "application/zip", corrupt_bytes),
        }

        with _MockSepaServer(routes) as srv, tempfile.TemporaryDirectory() as tmp:
            dl_dir = Path(tmp) / "downloads"
            dl_dir.mkdir(parents=True)
            existing = dl_dir / "sepa_latest.zip"
            existing.write_bytes(valid_bytes)

            with self.assertRaises(sepa_importer.SepaDownloadError) as ctx:
                sepa_importer.download_sepa_zip_atomic(
                    f"{srv.base_url}/files/sepa_latest.zip",
                    dl_dir,
                    timeout=5,
                )

            self.assertIn("--zip", str(ctx.exception))
            self.assertFalse((dl_dir / "sepa_latest.zip.part").exists())
            self.assertEqual(existing.read_bytes(), valid_bytes)
            self.assertTrue(zipfile.is_zipfile(existing))

    def test_http_503_and_timeout_fail_explicitly_with_zip_hint(self) -> None:
        routes_503 = {
            "/api/3/action/package_show?id=sepa-precios": (503, "text/plain", b"Service Unavailable"),
            "/dataset/sepa-precios": (503, "text/plain", b"Service Unavailable"),
        }
        with _MockSepaServer(routes_503) as srv, tempfile.TemporaryDirectory() as tmp:
            cfg = Path(tmp) / "config.json"
            cfg.write_text(json.dumps({"url": "http://127.0.0.1:3000", "token": ""}), encoding="utf-8")
            stderr = io.StringIO()
            stdout = io.StringIO()
            with redirect_stdout(stdout), redirect_stderr(stderr):
                code = sepa_importer.main(
                    [
                        "--config",
                        str(cfg),
                        "--auto-download",
                        "--download-dir",
                        str(Path(tmp) / "dl"),
                        "--dataset-url",
                        f"{srv.base_url}/dataset/sepa-precios",
                        "--download-timeout",
                        "2",
                        "--cache-only",
                    ]
                )
            self.assertNotEqual(code, 0)
            self.assertIn("--zip", stderr.getvalue())

        routes_timeout = {
            "/api/3/action/package_show?id=sepa-precios": (200, "application/json", b"{}"),
            "/dataset/sepa-precios": (200, "text/html", b"<html></html>"),
        }
        delays = {
            "/api/3/action/package_show?id=sepa-precios": 0.5,
            "/dataset/sepa-precios": 0.5,
        }
        with _MockSepaServer(routes_timeout, delay_paths=delays) as srv:
            with self.assertRaises(sepa_importer.SepaDownloadError) as ctx:
                sepa_importer.discover_latest_sepa_zip_url(
                    f"{srv.base_url}/dataset/sepa-precios",
                    timeout=0.1,
                )
            self.assertIn("--zip", str(ctx.exception))

    def test_non_ascii_es_ar_normalization_and_no_token_leak(self) -> None:
        # Normalización no-ASCII es-AR: Ñ, Á, É -> ASCII consistente con SQLite LOWER() / Rust to_lowercase()
        self.assertEqual(sepa_importer.normalize_marca("DOÑA ÁGUEDA ÉLITE"), "DONA AGUEDA ELITE")
        self.assertEqual(sepa_importer.normalize_marca("ÑANDÚ ÉPICO"), "NANDU EPICO")
        self.assertEqual(sepa_importer.sanitize_marca_sqlite("CAFÉ ÁRBOL"), "CAFE ARBOL")

        # Redondeo ROUND_HALF_UP exacto en centavos
        self.assertEqual(sepa_importer.parse_price_centavos("10.005"), 1001)
        self.assertEqual(sepa_importer.parse_price_centavos("1250,55"), 125055)

        # Ningún log ni estructura JSON filtrada expone el Bearer token
        secret = "erp_tok_SUPER_SECRET_123456"
        redacted = sepa_importer.redact_secrets(
            f"Fallo auth Authorization: Bearer {secret} con token={secret}",
            token=secret,
        )
        self.assertNotIn(secret, redacted)
        self.assertIn("[REDACTED]", redacted)

        sanitized = sepa_importer.sanitize_for_log(
            {
                "headers": {"Authorization": f"Bearer {secret}"},
                "token": secret,
                "nested": {"msg": f"error con {secret}"},
            },
            token=secret,
        )
        serialized = json.dumps(sanitized)
        self.assertNotIn(secret, serialized)
        self.assertIn("[REDACTED]", serialized)


if __name__ == "__main__":
    unittest.main()
