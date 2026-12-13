#!/bin/bash
estado_file="$HOME/.config/rofi/launcher_activo"

if [[ ! -f "$estado_file" ]]; then
    echo "style1" > "$estado_file"
fi

estado=$(<"$estado_file")

# Formato actual: styleN (1..16). Acepta también style-N y el antiguo
# typeN/styleN, que se traduce al número aplanado equivalente.
if [[ "$estado" =~ ^style-?([0-9]{1,2})$ ]]; then
    estilo=$((10#${BASH_REMATCH[1]}))
elif [[ "$estado" =~ ^type-?([1-4])/style-?([1-4])$ ]]; then
    estilo=$(( (10#${BASH_REMATCH[1]} - 1) * 4 + 10#${BASH_REMATCH[2]} ))
else
    estilo=1
fi

if (( estilo < 1 || estilo > 16 )); then
    estilo=1
fi

rasi_final="$HOME/.config/rofi/launchers/style${estilo}.rasi"

rofi -show drun -theme "$rasi_final"
