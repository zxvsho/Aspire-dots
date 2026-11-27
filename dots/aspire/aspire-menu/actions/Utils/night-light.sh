#!/bin/bash
# Activa/desactiva la luz nocturna (wlsunset). Si no está instalado, avisa.
set -euo pipefail

if ! command -v wlsunset >/dev/null 2>&1; then
    notify-send "Night Light" "wlsunset no está instalado." 2>/dev/null || true
    exit 0
fi

if pgrep -x wlsunset >/dev/null 2>&1; then
    pkill -x wlsunset
    notify-send "Night Light" "Desactivada." 2>/dev/null || true
else
    # Ajusta lat/lon si quieres; por defecto usa ubicación automática si está disponible.
    wlsunset -l 40.4 -L -3.7 >/dev/null 2>&1 &
    notify-send "Night Light" "Activada." 2>/dev/null || true
fi
exit 0