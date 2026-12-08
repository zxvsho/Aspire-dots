#!/bin/sh
set -eu

CONFIG=/etc/tuigreet/config.toml
BIN=/usr/local/bin/tuigreet-aspire-bin
TERM=${TERM:-linux}
export TERM

# fbcon shares a framebuffer across outputs. Fit the login in the upper-left
# area that also fits the smallest connected output on that graphics device.
console_size() (
  size=$(stty size 2>/dev/null) || return 0
  set -- $size
  [ "$#" -eq 2 ] && [ "$1" -gt 0 ] && [ "$2" -gt 0 ] || return 0
  rows=$1 cols=$2
  [ -r /sys/class/graphics/fb0/virtual_size ] || return 0
  IFS=, read -r fb_width fb_height < /sys/class/graphics/fb0/virtual_size || return 0
  cell_width=$((fb_width / cols))
  cell_height=$((fb_height / rows))
  [ "$cell_width" -gt 0 ] && [ "$cell_height" -gt 0 ] || return 0

  fb_device=$(readlink -e /sys/class/graphics/fb0/device) || return 0
  for card in /sys/class/drm/card[0-9]*; do
    [ -e "$card/device" ] || continue
    [ "$(readlink -e "$card/device")" = "$fb_device" ] || continue
    for output in "$card"-*; do
      [ -r "$output/modes" ] || continue
      read -r status < "$output/status" && [ "$status" = connected ] || continue
      read -r enabled < "$output/enabled" && [ "$enabled" = enabled ] || continue
      # The first DRM mode is the preferred size reported by this output.
      read -r mode < "$output/modes" || continue
      case "$mode" in
        *[!0-9x]*|x*|*x|*x*x*) continue ;;
        *x*) ;;
        *) continue ;;
      esac
      width=$((${mode%x*} / cell_width))
      height=$((${mode#*x} / cell_height))
      if [ "$width" -gt 0 ] && [ "$width" -lt "$cols" ]; then cols=$width; fi
      if [ "$height" -gt 0 ] && [ "$height" -lt "$rows" ]; then rows=$height; fi
    done
  done
  printf '%sx%s\n' "$cols" "$rows"
)

# Linux console palette: navy, amber and warm cream from Retro 82.
# The patched greeter uses slots 8–15 for the animated logo.
if [ "$TERM" = linux ]; then
  # setleds acts on stdin, which greetd connects to the login VT.
  if [ -t 0 ]; then
    /usr/bin/setleds -D +num 2>/dev/null || :
    ASPIRE_CONSOLE_SIZE=$(console_size)
    export ASPIRE_CONSOLE_SIZE
  fi
  printf '\033]P000172e\033]P13a5970\033]P23f8f8a\033]P365a5a1'
  printf '\033]P4faa968\033]P5a3ccc6\033]P6f6dcac\033]P7f6dcac'
  printf '\033]P88cbfb8\033]P9a3ccc6\033]Pac2d6ba\033]Pbdedab2'
  printf '\033]Pcf6dcac\033]Pdf8c793\033]Pefbb986\033]Pffaa968'
fi

printf '\033[0m\033[2J'

exec "$BIN" \
  --config "$CONFIG" \
  --user-menu \
  --remember \
  --remember-user-session \
  --cmd mango
