#!/bin/bash
# Actualiza la instalación de dotfiles con los cambios recientes del repositorio.
# La sincronización conserva los archivos que hayas modificado.

kitty --class aspire-update-sm --single-instance --title "ASPIRE — Actualización de dotfiles" -e bash -c '
cat ~/.dots/assets/logs/aspire-logo-large.txt 2>/dev/null
printf "\n"

echo "Sincronizando los dotfiles de ASPIRE..."
echo
# Copia del sincronizador: el original puede actualizarse mientras corre.
tmpdir=$(mktemp -d /tmp/aspire-dots-update.XXXXXX) || exit 1
if ! cp ~/.dots/scripts/sync-dotfiles.sh "$tmpdir/"; then
    echo "No se encontró el sincronizador de dotfiles."
    read -n 1 -s
    exit 1
fi
bash "$tmpdir/sync-dotfiles.sh"
status=$?
rm -rf "$tmpdir"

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
