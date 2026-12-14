#!/usr/bin/env bash
# Bootstrap de instalación de Aspire Dots en un solo comando.
# Uso: curl -fsSL https://raw.githubusercontent.com/zxvsho/Aspire-dots/main/bootstrap.sh | bash
set -euo pipefail

if [[ $EUID -eq 0 ]]; then
    echo "No ejecutes el instalador como root: hazlo con tu usuario (sudo se usa solo dentro)." >&2
    exit 1
fi

if ! command -v git >/dev/null 2>&1; then
    echo "Falta git; instálalo antes de ejecutar el instalador." >&2
    exit 1
fi

REPO_URL="https://github.com/zxvsho/Aspire-dots.git"
TMP_DIR="$(mktemp -d /tmp/aspire-dots-install.XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Descargando Aspire Dots..."
if ! git clone --depth 1 "$REPO_URL" "$TMP_DIR" >/dev/null 2>&1; then
    echo "No se pudo descargar el repositorio. Revisa la conexión." >&2
    exit 1
fi

echo "Ejecutando instalador..."
bash "$TMP_DIR/install.sh" "$@"

# Con --help/-h solo se muestra la ayuda: no se toca la shell.
for arg in "$@"; do
    case "$arg" in
        -h|--help) exit 0 ;;
    esac
done

# Configurar zsh como shell predeterminada si está disponible.
if command -v zsh >/dev/null 2>&1; then
    if [ "$(getent passwd "$USER" | cut -d: -f7)" != "$(command -v zsh)" ]; then
        chsh -s "$(command -v zsh)" "$USER" 2>/dev/null || true
        echo "zsh configurado como shell predeterminada."
    fi
fi

echo "Instalación completada. La carpeta temporal se eliminará automáticamente."
