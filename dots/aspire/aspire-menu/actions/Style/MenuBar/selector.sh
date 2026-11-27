#!/bin/bash
# aspire — Selector de temas de waybar (dmenu de rofi).
#
# Los temas viven en dos ubicaciones:
#   ~/.dots/assets/waybar-themes/<slug>/    → temas por defecto de aspire
#   ~/.dots/assets/custom-themes/<slug>/    → temas personalizados del usuario
#
# Cada tema contiene:
#   style.css    se importa tras colors.css (paleta del sistema, theme-engine)
#   config.jsonc  módulos/layout del tema
#   theme.toml   metadatos
#
# Al aplicar: genera ~/.config/waybar/style.css como wrapper con imports
# absolutos (colors.css del theme-engine + el tema), enlaza config.jsonc al
# archivo del tema, y reinicia waybar. Si waybar muere al instante, restaura
# el tema anterior.
#
# Uso: selector.sh            → menú rofi
#      selector.sh <slug>     → aplica directamente

set -euo pipefail

ASSETS="$HOME/.dots/assets/waybar-themes"
CUSTOM_ASSETS="$HOME/.dots/assets/custom-themes"
WB="$HOME/.config/waybar"
STATE="$WB/current"
PREV="$WB/.previous"
LOG=/tmp/waybar.log

notify() {
    notify-send -a "Style" -u normal "Waybar" "$1"
}

current_slug() {
    [[ -f "$STATE" ]] && cat "$STATE" || echo ""
}

apply_theme() {
    local slug="$1"
    local theme_dir=""

    # Buscar en themes por defecto primero, luego en custom
    if [[ -d "$ASSETS/$slug" ]]; then
        theme_dir="$ASSETS/$slug"
    elif [[ -d "$CUSTOM_ASSETS/$slug" ]]; then
        theme_dir="$CUSTOM_ASSETS/$slug"
    else
        notify "Tema desconocido: $slug"
        return 1
    fi

    mkdir -p "$PREV"
    [[ -f "$WB/style.css" ]] && cp "$WB/style.css" "$PREV/style.css"
    [[ -e "$WB/config.jsonc" ]] && cp -L "$WB/config.jsonc" "$PREV/config.jsonc"
    current_slug > "$PREV/current"

    cat > "$WB/style.css" <<EOF
/* aspire — ARCHIVO GENERADO por el selector de temas de waybar.
   No editar a mano: editar el tema en $theme_dir/style.css */
@import url("file://$HOME/.config/theme-engine/current/colors.css");
@import url("file://$theme_dir/style.css");
EOF
    ln -sfn "$theme_dir/config.jsonc" "$WB/config.jsonc"
    printf '%s\n' "$slug" > "$STATE"

    pkill -x waybar 2>/dev/null || true
    sleep 0.2
    setsid -f waybar > "$LOG" 2>&1 < /dev/null
    sleep 0.8
    if ! pgrep -x waybar > /dev/null; then
        cp "$PREV/style.css" "$WB/style.css" 2>/dev/null || true
        cp "$PREV/config.jsonc" "$WB/config.jsonc" 2>/dev/null || true
        cp "$PREV/current" "$STATE" 2>/dev/null || true
        setsid -f waybar > "$LOG" 2>&1 < /dev/null
        notify "$slug falló al arrancar; restaurado el tema anterior"
        return 1
    fi
    notify "Tema aplicado: $slug"
}

main() {
    [[ -d "$ASSETS" ]] || { notify "No existe $ASSETS"; exit 1; }

    local active items
    active="$(current_slug)"

    # Recoger temas de ambas carpetas: por defecto y personalizados
    local all_themes=()
    if [[ -d "$ASSETS" ]]; then
        while IFS= read -r t; do
            [[ -n "$t" ]] && all_themes+=("default|$t")
        done < <(find "$ASSETS" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort)
    fi
    if [[ -d "$CUSTOM_ASSETS" ]]; then
        while IFS= read -r t; do
            # Evitar duplicados si un custom theme tiene el mismo nombre
            local dup=0
            for d in "${all_themes[@]}"; do
                [[ "${d#*|}" == "$t" ]] && dup=1 && break
            done
            [[ $dup -eq 0 ]] && [[ -n "$t" ]] && all_themes+=("custom|$t")
        done < <(find "$CUSTOM_ASSETS" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort)
    fi

    [[ ${#all_themes[@]} -eq 0 ]] && { notify "No hay temas disponibles"; exit 1; }

    local lista=""
    local entry t source
    for entry in "${all_themes[@]}"; do
        source="${entry%%|*}"
        t="${entry#*|}"
        local prefix="  "
        [[ "$source" == "custom" ]] && prefix="✦ "
        if [[ "$t" == "$active" ]]; then
            lista+="● $t"$'\n'
        else
            lista+="${prefix}$t"$'\n'
        fi
    done

    local eleccion
    eleccion=$(printf '%s' "$lista" | rofi -dmenu -i -p "Tema de waybar" \
        -theme "$HOME/.config/rofi/launchers/retro-simple/style.rasi" 2>/dev/null) || exit 0
    [[ -z "$eleccion" ]] && exit 0

    eleccion=$(printf '%s' "$eleccion" | sed -E 's/^(●|✦|  )\s*//')
    apply_theme "$eleccion"
}

if [[ $# -ge 1 ]]; then
    apply_theme "$1"
else
    main
fi
