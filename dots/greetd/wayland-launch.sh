#!/bin/sh
set -eu

assets=/usr/local/share/aspire/greetd

if [ "${1:-}" = --client ]; then
  export GDK_BACKEND=wayland GTK_A11Y=none
  export LD_PRELOAD=/usr/lib/libgtk4-layer-shell.so.0
  if /usr/bin/python3 "$assets/wayland-greeter.py"; then
    printf 'success\n' > "$ASPIRE_GREETER_RESULT"
  fi
  /usr/bin/mmsg dispatch quit >/dev/null
  exit
fi

if [ -n "${XDG_RUNTIME_DIR:-}" ] && [ -S "${GREETD_SOCK:-}" ] && [ -x /usr/bin/mango ] &&
   [ -x /usr/bin/mmsg ] && [ -r /usr/lib/libgtk4-layer-shell.so.0 ]; then
  ASPIRE_GREETER_RESULT=$(mktemp "$XDG_RUNTIME_DIR/aspire-greeter.XXXXXX")
  export ASPIRE_GREETER_RESULT
  trap 'rm -f -- "$ASPIRE_GREETER_RESULT"' EXIT
  unset WAYLAND_DISPLAY DISPLAY
  layout=$(sed -n 's/^XKBLAYOUT=\([a-zA-Z0-9_,+-]*\)$/\1/p' /etc/vconsole.conf 2>/dev/null | head -n 1)
  config="$ASPIRE_GREETER_RESULT.conf"
  trap 'rm -f -- "$ASPIRE_GREETER_RESULT" "$config"' EXIT
  cat "$assets/wayland-mango.conf" > "$config"
  if [ -n "$layout" ]; then printf 'xkb_rules_layout=%s\n' "$layout" >> "$config"; fi
  /usr/bin/mango -c "$config" -s '/usr/local/bin/aspire-greeter --client' || :
  if [ "$(cat "$ASPIRE_GREETER_RESULT")" = success ]; then
    exit 0
  fi
  rm -f -- "$ASPIRE_GREETER_RESULT" "$config"
  trap - EXIT
fi

printf '\nNo se pudo abrir el login Wayland de Aspire. Pulsa Ctrl+Alt+F2 para iniciar sesión en consola.\n' >&2
# Stay idle so greetd does not continually reopen the failed graphical login.
exec /usr/bin/sleep infinity
