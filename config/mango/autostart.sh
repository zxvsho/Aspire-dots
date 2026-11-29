#!/bin/bash

set +e

# Portales y Seguridad indispensables
/usr/lib/xdg-desktop-portal-wlr >/dev/null 2>&1 &
/usr/lib/xfce-polkit/xfce-polkit >/dev/null 2>&1 &

# Notificaciones
mako >/dev/null 2>&1 &

# Fondos y colores del escritorio (sustituye a waypaper)
~/.local/bin/aspire-bg --restore &

# Servidor de foot (un solo proceso para footclient)
foot --server >/tmp/foot-server.log 2>&1 &

# Top bar (waybar)
waybar >/tmp/waybar.log 2>&1 &

# Iniciar WOB (Wayland Overlay Bar)
rm -f /tmp/wobpipe
mkfifo /tmp/wobpipe
tail -f /tmp/wobpipe | wob &

# Escala de pantalla para aplicaciones XWayland
echo "Xft.dpi: 140" | xrdb -merge

# Portapapeles (persistencia)
wl-clip-persist --clipboard regular --reconnect-tries 0 >/dev/null 2>&1 &

# Historial del portapapeles para aspire-clip (cliphist)
wl-paste --type text --watch cliphist store >/dev/null 2>&1 &
wl-paste --type image --watch cliphist store >/dev/null 2>&1 &
