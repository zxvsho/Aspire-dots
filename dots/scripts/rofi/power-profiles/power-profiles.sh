#!/usr/bin/env bash
# Menú Rofi de perfiles de energía (powerprofiles-daemon).
# Basado en el estilo de applets/type-1/style-1.rasi de adi1090x/rofi.
# Reemplaza al selector de la TUI aspire-battery: clic en Waybar y Super+P.
set -u

THEME="$HOME/.dots/scripts/rofi/power-profiles/style-1.rasi"

# Fuente activa (familia + tamaño) de los dotfiles, sin fijarla aquí.
font_spec=""
if [[ -r "$HOME/.config/rofi/fonts/font.rasi" ]]; then
    while IFS= read -r line; do
        if [[ "$line" =~ ^[[:space:]]*font:[[:space:]]*\"([^\"]+)\" ]]; then
            font_spec="${BASH_REMATCH[1]}"
            break
        fi
    done < "$HOME/.config/rofi/fonts/font.rasi"
fi
font_opt=()
[[ -n "$font_spec" ]] && font_opt=(-theme-str "* { font: \"${font_spec}\"; }")

# `powerprofilesctl get` tarda ~0,2 s (arranque de Python). La misma propiedad
# vía D-Bus con busctl tarda ~0,01 s, que es lo que se nota al abrir el menú.
profile_get() {
    local raw
    raw=$(busctl get-property net.hadess.PowerProfiles \
        /net/hadess/PowerProfiles net.hadess.PowerProfiles ActiveProfile 2>/dev/null || true)
    if [[ -n "$raw" ]]; then
        printf '%s' "$raw" | sed -n 's/^s "\(.*\)"$/\1/p'
        return
    fi
    powerprofilesctl get 2>/dev/null | tr -d '[:space:]' || true
}

active=$(profile_get)
[[ -z "$active" ]] && active="unknown"

# Consumo actual del sistema, leído de la batería (W). Se muestra donde antes
# estaba el texto del perfil activo; el perfil ya se indica con el punto.
watts=""
bat_icon="󰁹"       # respaldo: batería genérica
bat_level=""
battery_dir=""
for candidate in /sys/class/power_supply/BAT*; do
    [[ -r "$candidate/capacity" ]] && { battery_dir="$candidate"; break; }
done
if [[ -n "$battery_dir" ]]; then
    read_field() {
        local value=""
        [[ -r "$battery_dir/$1" ]] && IFS= read -r value < "$battery_dir/$1" || value=""
        printf '%s' "${value//[[:space:]]/}"
    }
    watts=$(awk -v pn="$(read_field power_now)" \
        -v i="$(read_field current_now)" -v v="$(read_field voltage_now)" 'BEGIN {
        if (pn != "") {
            p = pn; if (p < 0) p = -p; printf "%.1f", p / 1000000
        } else if (i != "" && v != "") {
            a = i; b = v; if (a < 0) a = -a; if (b < 0) b = -b
            printf "%.1f", a * b / 1000000000000
        }
    }')

    status=$(read_field status)
    bat_level=$(read_field capacity)
    if [[ "$status" == "Charging" ]]; then
        bat_icon="󰂄"                        # cargando
    elif [[ "$status" == "Full" ]]; then
        bat_icon="󰂅"                        # llena
    elif (( bat_level >= 90 )); then bat_icon="󰂂"
    elif (( bat_level >= 80 )); then bat_icon="󰂁"
    elif (( bat_level >= 70 )); then bat_icon="󰂀"
    elif (( bat_level >= 60 )); then bat_icon="󰁿"
    elif (( bat_level >= 50 )); then bat_icon="󰁾"
    elif (( bat_level >= 40 )); then bat_icon="󰁽"
    elif (( bat_level >= 30 )); then bat_icon="󰁼"
    elif (( bat_level >= 20 )); then bat_icon="󰁻"
    elif (( bat_level >= 10 )); then bat_icon="󰁺"
    else bat_icon="󰂃"                       # nivel crítico
    fi
fi
mesg="Consumo ${watts:-—} W · BAT ${bat_level:-—}%"

# Sin caracteres añadidos: Rofi marca la fila activa con -a (estilo active
# del .rasi) y el cursor arranca ahí con -selected-row.
case "$active" in
    power-saver)  active_index=0 ;;
    balanced)     active_index=1 ;;
    performance)  active_index=2 ;;
    *)            active_index=0 ;;
esac

option_saver="󰌪  power-saver"
option_balanced="󰑲  balanced"
option_performance="󰑣  performance"

selected_opt=(-a "$active_index" -selected-row "$active_index")

chosen=$(printf '%s\n%s\n%s\n' \
    "$option_saver" "$option_balanced" "$option_performance" | \
    rofi "${font_opt[@]}" \
        -theme-str "window {width: 320px;}" \
        -theme-str "listview {columns: 1; lines: 3;}" \
        -theme-str "textbox-prompt-colon {str: \"${bat_icon}\";}" \
        -dmenu -p "PROFILE" -mesg "$mesg" \
        "${selected_opt[@]}" -markup-rows -theme "$THEME") || exit 0

[[ -z "$chosen" ]] && exit 0

case "$chosen" in
    "$option_saver")      key="power-saver" ;;
    "$option_balanced")   key="balanced" ;;
    "$option_performance") key="performance" ;;
    *) exit 0 ;;
esac

if output=$(powerprofilesctl set "$key" 2>&1); then
    notify-send -u low "Power profile" "Activo: ${key}"
else
    notify-send -u critical "Power profile" "Error: ${output}"
fi
