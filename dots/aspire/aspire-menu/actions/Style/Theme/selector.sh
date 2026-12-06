#!/usr/bin/env bash
set -euo pipefail

ASPIRE_BG="$HOME/.local/bin/aspire-bg"
ROFI_THEME="$HOME/.config/rofi/launchers/retro-simple/style.rasi"

if ! command -v tinty >/dev/null 2>&1; then
    printf 'No se encontró tinty en PATH.\n' >&2
    exit 127
fi
if ! command -v rofi >/dev/null 2>&1; then
    printf 'No se encontró rofi en PATH.\n' >&2
    exit 127
fi
if [[ ! -x "$ASPIRE_BG" ]]; then
    printf 'No se encontró Aspire BG ejecutable en %s.\n' "$ASPIRE_BG" >&2
    exit 127
fi

standard_schemes=$(tinty list)
custom_schemes=$(tinty list --custom-schemes)
schemes=$(printf '%s\n%s\n' "$standard_schemes" "$custom_schemes" |
    sed '/^[[:space:]]*$/d' | sort -u)
if [[ -z "$schemes" ]]; then
    printf 'Tinty no devolvió esquemas disponibles.\n' >&2
    exit 1
fi

choice=$(printf '%s\n' "$schemes" | rofi -dmenu -i -p "Esquema Tinty" \
    -theme "$ROFI_THEME" 2>/dev/null) || exit 0
[[ -z "$choice" ]] && exit 0

"$ASPIRE_BG" --set-tinty-theme "$choice"
