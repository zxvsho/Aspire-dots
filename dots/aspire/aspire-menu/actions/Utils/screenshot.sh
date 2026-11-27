#!/bin/bash
# screenshot.sh — captura → portapapeles (y opcionalmente disco)
#
# Uso: screenshot.sh [region|full|region-save|full-save]
#   region       área; solo portapapeles (sin preguntar ni guardar a disco)
#   full         pantalla completa; solo portapapeles
#   region-save  área; portapapeles + guarda en disco (~/Imágenes/Screenshots)
#   full-save    pantalla completa; portapapeles + guarda en disco
#
# La carpeta destino se crea con mkdir -p si no existe.
# En region*, ESC en slurp cancela todo (no copia ni guarda nada).

set -u

BASE_DIR="$(xdg-user-dir PICTURES 2>/dev/null)"
[[ -z "$BASE_DIR" || "$BASE_DIR" == "$HOME" ]] && BASE_DIR="$HOME/Imágenes"
DIR="${SCREENSHOT_DIR:-$BASE_DIR/Screenshots}"

TMP="$(mktemp --suffix=.png /tmp/captura-XXXXXX)"

MODE="${1:-region}"
case "$MODE" in
    region|full|region-save|full-save) ;;
    *)
        echo "uso: screenshot.sh [region|full|region-save|full-save]" >&2
        rm -f "$TMP"
        exit 2
        ;;
esac

case "$MODE" in
    *-save) SAVE=1 ;;
    *)      SAVE=0 ;;
esac

# 1. Capturar
if [[ "$MODE" == region* ]]; then
    # slurp SIN atenuado: fondo y relleno transparentes, borde fino (2px)
    geo="$(slurp -b '#00000000' -s '#00000000' -w 2 -c '#d3c6aaff')" || { rm -f "$TMP"; exit 0; }
    # esperar a que el compositor quite el overlay de slurp antes de capturar (evita la línea negra)
    sleep 0.1
    grim -g "$geo" "$TMP" || { rm -f "$TMP"; exit 1; }
else
    grim "$TMP" || { rm -f "$TMP"; exit 1; }
fi

# 2. Al portapapeles SIEMPRE
wl-copy --type image/png < "$TMP"

# 3. Disco o solo portapapeles
if [[ $SAVE -eq 1 ]]; then
    mkdir -p "$DIR"
    base="$DIR/captura-$(date +%Y%m%d-%H%M%S)"
    dest="$base.png"
    n=1
    while [[ -e "$dest" ]]; do
        dest="$base-$n.png"
        n=$((n + 1))
    done
    mv "$TMP" "$dest"
    notify-send "💾 Captura guardada" "$dest (y en el portapapeles)" -t 3000
else
    rm -f "$TMP"
    notify-send "📸 Captura en el portapapeles" "Historial: aspire-clip (SUPER+v)" -t 2000
fi
exit 0
