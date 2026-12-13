#!/bin/bash
estado_file="$HOME/.config/rofi/powermenu_activo"

opciones=""
for s in {1..5}; do
    opciones="${opciones}Style ${s}\n"
done

eleccion=$(echo -e "$opciones" | rofi -dmenu -i -p "Elige el powermenu:" -theme ~/.config/rofi/launchers/selector/style.rasi)

if [[ -z "$eleccion" ]]; then
    exit 0
fi

estilo=$(echo "$eleccion" | grep -oP 'Style \K[0-9]+')
echo "style${estilo}" > "$estado_file"
