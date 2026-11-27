#!/bin/bash

CONFIG_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/aspire-bg/config.ini"

if ! command -v swaylock >/dev/null 2>&1; then
    printf 'Error: swaylock no está instalado o no está en PATH.\n' >&2
    notify-send "Bloqueo de pantalla" "No se encontró swaylock." 2>/dev/null || true
    exit 127
fi

if [[ ! -r "$CONFIG_FILE" ]]; then
    printf 'Error: no se puede leer la configuración de Aspire BG: %s\n' "$CONFIG_FILE" >&2
    notify-send "Bloqueo de pantalla" "No se pudo leer la configuración de Aspire BG." 2>/dev/null || true
    exit 1
fi

WALLPAPER=$(sed -n 's/^wallpaper = //p' "$CONFIG_FILE")
if [[ -z "$WALLPAPER" || ! -r "$WALLPAPER" ]]; then
    printf 'Error: no se puede leer el fondo configurado por Aspire BG: %s\n' "$WALLPAPER" >&2
    notify-send "Bloqueo de pantalla" "El fondo configurado por Aspire BG no está disponible." 2>/dev/null || true
    exit 1
fi

exec swaylock \
    --image "$WALLPAPER" \
    --scaling fill \
    --indicator-radius 100 \
    --indicator-thickness 7 \
    --ring-color 4c566a \
    --key-hl-color 88c0d0 \
    --text-color eceff4 \
    --inside-color 2e344088 \
    --inside-clear-color 81a1c188
