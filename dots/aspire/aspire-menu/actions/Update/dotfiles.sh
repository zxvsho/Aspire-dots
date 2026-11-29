#!/bin/bash
# Actualiza los dotfiles de ASPIRE descargando la última versión del repositorio.

kitty --class aspire-update-sm --single-instance --title "ASPIRE — Actualización de dotfiles" -e bash -c '
cat ~/.dots/assets/aspire-logo.txt 2>/dev/null
printf "\n"

echo "Descargando la última versión de los dotfiles de ASPIRE..."
echo
REPO_URL="https://github.com/zxvsho/Aspire-dots.git"
TMP_DIR="$(mktemp -d /tmp/aspire-dots-update.XXXXXX)"
status=0
if git clone --depth 1 "$REPO_URL" "$TMP_DIR" >/tmp/aspire-dots-clone.log 2>&1; then
    if [ -d "$TMP_DIR/dots" ]; then
        cp -a "$TMP_DIR/dots/." "$HOME/.dots/"
        status=$?
    else
        echo "El repositorio no contiene la carpeta dots/."
        status=1
    fi
else
    echo "No se pudo clonar el repositorio. Revisa la red."
    cat /tmp/aspire-dots-clone.log
    status=1
fi

# Limpieza: no dejar basura del repositorio descargado.
rm -rf "$TMP_DIR" /tmp/aspire-dots-clone.log

echo
if [ "$status" -eq 0 ]; then
    notify-send "ASPIRE" "Dotfiles actualizados correctamente." 2>/dev/null
    echo "Dotfiles listos. Pulsa cualquier tecla para cerrar."
else
    notify-send "ASPIRE" "La actualización de dotfiles falló." 2>/dev/null
    echo "Falló la actualización. Pulsa cualquier tecla para cerrar."
fi
read -n 1 -s
'