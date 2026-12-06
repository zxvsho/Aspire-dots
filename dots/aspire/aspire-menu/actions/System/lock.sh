#!/bin/bash

CONFIG_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/aspire-bg/config.ini"
COLOR_WALLPAPER_FILE="$HOME/.config/color-engine/last-wallpaper"
ASPIRE_BG="$HOME/.local/bin/aspire-bg"

if ! command -v swaylock >/dev/null 2>&1; then
    printf 'Error: swaylock no está instalado o no está en PATH.\n' >&2
    notify-send "Bloqueo de pantalla" "No se encontró swaylock." 2>/dev/null || true
    exit 127
fi

WALLPAPER=""
if [[ -x "$ASPIRE_BG" ]]; then
    WALLPAPER=$("$ASPIRE_BG" --status 2>/dev/null | sed -n 's/^wallpaper: //p')
fi

if [[ ! -r "$WALLPAPER" && -r "$COLOR_WALLPAPER_FILE" ]]; then
    WALLPAPER=$(<"$COLOR_WALLPAPER_FILE")
fi

if [[ ! -r "$WALLPAPER" && -r "$CONFIG_FILE" ]]; then
    WALLPAPER=$(sed -n 's/^wallpaper = //p' "$CONFIG_FILE")
fi

if [[ -z "$WALLPAPER" || ! -r "$WALLPAPER" ]]; then
    printf 'Error: no se encontró un fondo de pantalla legible para el bloqueo: %s\n' "$WALLPAPER" >&2
    notify-send "Bloqueo de pantalla" "No se encontró un fondo legible." 2>/dev/null || true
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
