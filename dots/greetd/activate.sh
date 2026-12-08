#!/usr/bin/env bash
set -euo pipefail

DOTS="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
INSTALLED_BIN=/usr/local/bin/tuigreet-aspire-bin

render_config() {
  # Tuigreet recarga el TOML y usa display.greeting al redibujar.
  awk -v logo="$DOTS/aspire-logo-large.txt" '
    { print }
    /^\[display\]$/ {
      print "greeting = \"\"\""
      while ((getline line < logo) > 0) print line
      close(logo)
      print "\"\"\""
    }
  ' "$DOTS/tuigreet-config.toml"
}

if [[ ${1:-} == --print-config ]]; then
  render_config
  exit
fi

if [[ ${EUID} -ne 0 ]]; then
  echo "ERROR: ejecuta con sudo: sudo bash $0" >&2
  exit 1
fi

install_theme() {
  mkdir -p /etc/tuigreet /usr/local/share/aspire/greetd
  python3 "$DOTS/lock-font.py" /usr/share/kbd/consolefonts/default8x16.psfu.gz \
    /usr/local/share/aspire/greetd/retro82.psfu
  install -Dm644 "$DOTS/console.conf" /etc/systemd/system/greetd.service.d/aspire-console.conf
  local config_tmp
  config_tmp="$(mktemp /etc/tuigreet/.config.toml.XXXXXX)"
  if ! render_config > "$config_tmp" || ! chmod 0644 "$config_tmp"; then
    rm -f -- "$config_tmp"
    return 1
  fi
  install -Dm755 "$DOTS/tuigreet-aspire-launch.sh" /usr/local/bin/tuigreet-aspire
  install -Dm644 "$DOTS/aspire-logo-large.txt" /etc/greetd/aspire-logo-large.txt
  mv -f -- "$config_tmp" /etc/tuigreet/config.toml
  systemctl daemon-reload
}

install_wayland() {
  local assets=/usr/local/share/aspire/greetd
  install -Dm755 "$DOTS/wayland-launch.sh" /usr/local/bin/aspire-greeter
  install -Dm644 "$DOTS/wayland-greeter.py" "$DOTS/wayland-greeter.css" \
    "$DOTS/wayland-mango.conf" "$DOTS/../assets/aspire-logo.txt" -t "$assets"
}

if [[ ${1:-} == --wayland ]]; then
  config=/etc/greetd/config.toml
  install_wayland
  if grep -Fxq 'command = "/usr/local/bin/aspire-greeter"' "$config"; then
    echo "Greeter Wayland actualizado."
    exit
  fi
  if ! grep -Fxq 'command = "/usr/local/bin/tuigreet-aspire"' "$config"; then
    echo "ERROR: $config no usa el lanzador de Aspire." >&2
    exit 1
  fi
  backup="$(mktemp /etc/greetd/config.toml.before-wayland.XXXXXX)"
  cp -p -- "$config" "$backup"
  pending="$(mktemp /etc/greetd/.config.toml.XXXXXX)"
  sed 's|^command = "/usr/local/bin/tuigreet-aspire"$|command = "/usr/local/bin/aspire-greeter"|' \
    "$config" > "$pending"
  chmod 0644 "$pending"
  mv -f -- "$pending" "$config"
  printf 'Greeter Wayland instalado para el próximo arranque. Copia anterior: %s\n' "$backup"
  exit
fi

if [[ ${1:-} == --theme-only ]]; then
  candidate="${2:-$INSTALLED_BIN}"
  if [[ ! -x "$candidate" ]]; then
    echo "ERROR: falta el binario parcheado $candidate" >&2
    exit 1
  fi
  backup="$(mktemp -d /etc/greetd/aspire-theme-backup.XXXXXX)"
  for file in /etc/tuigreet/config.toml /etc/greetd/aspire-logo-large.txt /usr/local/bin/tuigreet-aspire "$INSTALLED_BIN"; do
    if [[ -f "$file" ]]; then cp -a -- "$file" "$backup/"; fi
  done
  install_theme
  install_wayland
  if [[ "$candidate" != "$INSTALLED_BIN" ]]; then
    install -m755 "$candidate" "${INSTALLED_BIN}.new"
    mv -f -- "${INSTALLED_BIN}.new" "$INSTALLED_BIN"
  fi
  printf 'Tema instalado. Copia anterior: %s\n' "$backup"
  exit
fi

BUILT="${1:-/tmp/opencode/tuigreet-src/target/release/tuigreet}"

if [[ ! -x "$BUILT" && ! -x "$INSTALLED_BIN" ]]; then
  echo "ERROR: falta el binario parcheado $BUILT" >&2
  echo "       (o ya instalado en $INSTALLED_BIN)" >&2
  exit 1
fi

# Back up existing greetd / tuigreet configuration before replacing it.
if [[ -f /etc/greetd/config.toml && ! -f /etc/greetd/config.toml.bak-before-aspire ]]; then
  cp -a /etc/greetd/config.toml /etc/greetd/config.toml.bak-before-aspire
fi
if [[ -f /etc/tuigreet/config.toml && ! -f /etc/tuigreet/config.toml.bak-before-aspire ]]; then
  mkdir -p /etc/tuigreet
  cp -a /etc/tuigreet/config.toml /etc/tuigreet/config.toml.bak-before-aspire
fi

if [[ -x "$BUILT" && "$BUILT" != "$INSTALLED_BIN" ]]; then
  install -Dm755 "$BUILT" "$INSTALLED_BIN"
fi
install_theme
install_wayland

install -Dm644 /dev/null /etc/greetd/config.toml
cat > /etc/greetd/config.toml <<'TOML'
[terminal]
vt = 1

[default_session]
command = "/usr/local/bin/aspire-greeter"
user = "greeter"
TOML

chown root:root /etc/greetd/config.toml /etc/greetd/aspire-logo-large.txt \
  /etc/tuigreet/config.toml /usr/local/bin/tuigreet-aspire-bin \
  /usr/local/bin/tuigreet-aspire
chmod 0644 /etc/greetd/config.toml /etc/greetd/aspire-logo-large.txt \
  /etc/tuigreet/config.toml
chmod 0755 /usr/local/bin/tuigreet-aspire-bin /usr/local/bin/tuigreet-aspire

systemctl daemon-reload

# Required by tuigreet's --remember* options.
mkdir -p /var/cache/tuigreet
chown greeter:greeter /var/cache/tuigreet
chmod 0755 /var/cache/tuigreet

# Migrate installations that still have the previous greeter enabled.
for unit in ly.service ly@tty1.service ly@tty2.service ly-kmsconvt@tty1.service ly-kmsconvt@tty2.service; do
  if systemctl is-enabled --quiet "$unit"; then
    systemctl disable "$unit"
  fi
done
systemctl enable greetd.service

echo "=== greetd ==="
systemctl --no-pager --full status greetd.service | sed -n '1,15p' || true
echo "=== Greetd enabled ==="
systemctl is-enabled greetd.service || true
echo
echo "Greetd iniciará en el próximo arranque."
