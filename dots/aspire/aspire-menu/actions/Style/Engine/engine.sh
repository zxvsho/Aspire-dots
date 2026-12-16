#!/usr/bin/env bash
# Cambia entre los dos motores de color del dotfile:
#   matugen  genera la paleta dinámica a partir del fondo activo
#   tinty    aplica el tema gestionado por Tinty / aspire-bg
set -u

config_dir=${XDG_CONFIG_HOME:-$HOME/.config}
state_dir="$config_dir/color-engine"
state_file="$state_dir/active"
wallpaper_file="$state_dir/last-wallpaper"
matugen_config="$config_dir/matugen/config.toml"

notify() {
    command -v notify-send >/dev/null && notify-send 'Motor de color' "$1" 2>/dev/null
    return 0
}

save_engine() {
    mkdir -p "$state_dir" && printf '%s\n' "$1" >"$state_file"
}

case "${1:-}" in
    matugen)
        wallpaper=$(cat "$wallpaper_file" 2>/dev/null)
        if [[ ! -f "$wallpaper" ]]; then
            notify 'No hay un fondo activo para generar los colores.'
            exit 1
        fi
        if [[ ! -f "$matugen_config" ]]; then
            notify 'Falta ~/.config/matugen/config.toml.'
            exit 1
        fi
        if matugen image "$wallpaper" -c "$matugen_config" --prefer saturation >/dev/null 2>&1; then
            save_engine matugen
            notify 'Colores dinámicos (matugen) activados.'
        else
            notify 'Matugen no pudo generar los colores.'
            exit 1
        fi
        ;;
    tinty)
        if aspire-bg --apply-colors >/dev/null 2>&1; then
            save_engine tinty
            notify 'Tema de Tinty aplicado.'
        else
            notify 'No se pudo aplicar el tema de Tinty.'
            exit 1
        fi
        ;;
    *)
        printf 'Uso: %s [matugen|tinty]\n' "$0" >&2
        exit 2
        ;;
esac
