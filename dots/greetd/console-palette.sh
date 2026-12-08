#!/bin/sh
# Aplica la paleta Retro 82 a consolas Linux.
# No modifica el tema del greeter Wayland.
for tty in "$@"; do
  case "$tty" in
    /dev/*) ;;
    tty[0-9]*) tty=/dev/$tty ;;
    *) continue ;;
  esac
  [ -c "$tty" ] || continue
  printf '\033]P000172e\033]P13a5970\033]P23f8f8a\033]P365a5a1' > "$tty" 2>/dev/null || continue
  printf '\033]P4faa968\033]P5a3ccc6\033]P6f6dcac\033]P7f6dcac' > "$tty" 2>/dev/null || continue
  printf '\033]P88cbfb8\033]P9a3ccc6\033]Pac2d6ba\033]Pbdedab2' > "$tty" 2>/dev/null || continue
  printf '\033]Pcf6dcac\033]Pdf8c793\033]Pefbb986\033]Pffaa968' > "$tty" 2>/dev/null || continue
  printf '\033[0m' > "$tty" 2>/dev/null || true
done
