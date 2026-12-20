#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
IMPORTER_PY="$SCRIPT_DIR/sepa_importer.py"
DEFAULT_CONFIG="$REPO_ROOT/.sepa-import/config.json"

if [[ ! -f "$IMPORTER_PY" ]]; then
  echo "[ERROR] No se encontró $IMPORTER_PY" >&2
  exit 1
fi

find_python() {
  for cand in python3 python; do
    if command -v "$cand" >/dev/null 2>&1; then
      if "$cand" -c "import sys; raise SystemExit(0 if sys.version_info >= (3, 9) else 1)" >/dev/null 2>&1; then
        echo "$cand"
        return 0
      fi
    fi
  done
  return 1
}

PYTHON_BIN="$(find_python)" || {
  echo "[ERROR] Se requiere Python >= 3.9 en PATH." >&2
  exit 1
}

HAS_CONFIG_ARG=0
HAS_ZIP_OR_AUTO=0
PASS_ARGS=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --config)
      HAS_CONFIG_ARG=1
      PASS_ARGS+=("$1" "${2:-}")
      shift 2
      ;;
    --zip)
      HAS_ZIP_OR_AUTO=1
      PASS_ARGS+=("$1" "${2:-}")
      shift 2
      ;;
    --auto-download)
      HAS_ZIP_OR_AUTO=1
      PASS_ARGS+=("$1")
      shift
      ;;
    --download-dir|--dataset-url|--fallback-local|--download-timeout|--url|--token|--modo|--price-strategy|--scope|--batch-size|--workers|--cache-dir|--transport|--limit-batches)
      PASS_ARGS+=("$1" "${2:-}")
      shift 2
      ;;
    --dry-run|--with-proveedores|--rebuild-cache|--cache-only)
      PASS_ARGS+=("$1")
      shift
      ;;
    -h|--help)
      "$PYTHON_BIN" "$IMPORTER_PY" --help
      exit 0
      ;;
    *)
      PASS_ARGS+=("$1")
      shift
      ;;
  esac
done

CMD=("$PYTHON_BIN" "$IMPORTER_PY")
if [[ $HAS_CONFIG_ARG -eq 0 ]]; then
  CMD+=(--config "$DEFAULT_CONFIG")
fi
if [[ $HAS_ZIP_OR_AUTO -eq 0 ]]; then
  CMD+=(--auto-download)
fi
if [[ ${#PASS_ARGS[@]} -gt 0 ]]; then
  CMD+=("${PASS_ARGS[@]}")
fi

"${CMD[@]}"
