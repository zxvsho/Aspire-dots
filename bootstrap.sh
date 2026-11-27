#!/usr/bin/env bash
# Bootstrap de instalación de Aspire Dots en un solo comando.
set -euo pipefail

REPO_URL="https://github.com/zxvsho/Aspire-dots.git"
TMP_DIR="$(mktemp -d /tmp/aspire-dots-install.XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Descargando Aspire Dots..."
git clone --depth 1 "$REPO_URL" "$TMP_DIR" >/dev/null 2>&1

echo "Ejecutando instalador..."
bash "$TMP_DIR/install.sh" "$@"

echo "Instalación completada. La carpeta temporal se eliminará automáticamente."
