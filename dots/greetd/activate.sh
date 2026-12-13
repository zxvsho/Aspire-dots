#!/usr/bin/env bash
set -euo pipefail

DOTS="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ASSETS=/usr/local/share/aspire/greetd
CONFIG=/etc/greetd/config.toml
CACHE=/var/cache/aspire-greeter
PALETTE_CACHE=/var/cache/aspire-greeter-palette
UNITS=/etc/systemd/system

if [[ $EUID != 0 ]]; then
  echo "ERROR: ejecuta con sudo: sudo $0" >&2
  exit 1
fi

if [[ -n ${1:-} && $1 != --wayland ]]; then
  echo "Uso: $0 [--wayland]" >&2
  exit 2
fi

if [[ ${1:-} == --wayland ]] &&
   ! grep -Eq '^command = "/usr/local/bin/(aspire-greeter|tuigreet-aspire)"$' "$CONFIG"; then
  echo "ERROR: $CONFIG no usa un lanzador de Aspire." >&2
  exit 1
fi

install -Dm755 "$DOTS/wayland-launch.sh" /usr/local/bin/aspire-greeter
install -Dm755 "$DOTS/console-palette.sh" /usr/local/bin/aspire-console-palette
install -Dm644 "$DOTS/wayland-greeter.py" "$DOTS/wayland-greeter.css" \
  "$DOTS/palette.py" "$DOTS/wayland-mango.conf" "$DOTS/../assets/aspire-logo.txt" -t "$ASSETS"
install -Dm644 "$DOTS/console.conf" /etc/systemd/system/greetd.service.d/aspire-console.conf
install -Dm644 "$DOTS/getty-console.conf" /etc/systemd/system/getty@tty2.service.d/aspire-console.conf
install -Dm644 "$DOTS/getty-console.conf" /etc/systemd/system/getty@tty3.service.d/aspire-console.conf

theme_account=${SUDO_UID:-${PKEXEC_UID:-0}}
if [[ $theme_account =~ ^[0-9]+$ && $theme_account != 0 ]] &&
   account="$(getent passwd "$theme_account")"; then
  IFS=: read -r theme_user _ theme_uid _ _ theme_home _ <<< "$account"
  if [[ $theme_home != /* || $theme_home == *$'\n'* || $theme_home == *$'\r'* || $theme_home == *\\ ]]; then
    echo "Aviso: no se pudo configurar la paleta para $theme_user." >&2
  else
    theme_dir="${theme_home//%/%%}/.config/theme-engine"
    install -d -o "$theme_uid" -g root -m 0755 "$PALETTE_CACHE"
    cat > "$UNITS/aspire-greeter-palette.path" <<UNIT
[Unit]
Description=Detect changes to the active Aspire palette

[Path]
PathChanged=$theme_dir
PathChanged=$theme_dir/current/colors.rasi
PathChanged=$theme_dir/colors.rasi

[Install]
WantedBy=multi-user.target
UNIT
    cat > "$UNITS/aspire-greeter-palette.service" <<UNIT
[Unit]
Description=Publish the active Aspire palette for greetd

[Service]
Type=oneshot
User=$theme_uid
ExecStart=/usr/bin/python3 -B $ASSETS/palette.py
NoNewPrivileges=yes
ProtectSystem=strict
ReadWritePaths=$PALETTE_CACHE
TimeoutStartSec=10s
UNIT
  fi
fi

install -d -o greeter -g greeter -m 0755 "$CACHE"
if [[ -d /var/cache/tuigreet && ! -e $CACHE/lastuser ]]; then
  # Read the previous greeter's cache with the same permissions as its owner.
  runuser -u greeter -- sh -c '
    for file in /var/cache/tuigreet/lastuser /var/cache/tuigreet/lastsession-path-*; do
      if [ -f "$file" ]; then cp --update=none -- "$file" "$1/"; fi
    done
  ' sh "$CACHE" || echo "Aviso: no se pudo copiar todo el historial de sesiones." >&2
fi

if ! grep -Fxq 'command = "/usr/local/bin/aspire-greeter"' "$CONFIG"; then
  if [[ -f $CONFIG && ! -e $CONFIG.bak-before-aspire ]]; then
    cp -p -- "$CONFIG" "$CONFIG.bak-before-aspire"
  fi
  pending="$(mktemp /etc/greetd/.config.toml.XXXXXX)"
  if grep -Fxq 'command = "/usr/local/bin/tuigreet-aspire"' "$CONFIG"; then
    sed 's|^command = "/usr/local/bin/tuigreet-aspire"$|command = "/usr/local/bin/aspire-greeter"|' \
      "$CONFIG" > "$pending"
  else
    cat > "$pending" <<'TOML'
[terminal]
vt = 1

[default_session]
command = "/usr/local/bin/aspire-greeter"
user = "greeter"
TOML
  fi
  chmod 0644 "$pending"
  mv -f -- "$pending" "$CONFIG"
fi

if [[ ${1:-} != --wayland ]]; then
  # Migrate installations that still have the previous display manager enabled.
  for unit in ly.service ly@tty1.service ly@tty2.service ly-kmsconvt@tty1.service ly-kmsconvt@tty2.service; do
    if systemctl is-enabled --quiet "$unit"; then
      systemctl disable "$unit"
    fi
  done
  systemctl enable greetd.service
fi
systemctl daemon-reload
if [[ -f $UNITS/aspire-greeter-palette.path ]]; then
  if ! systemctl enable aspire-greeter-palette.path ||
     ! systemctl restart aspire-greeter-palette.path ||
     ! systemctl start aspire-greeter-palette.service; then
    echo "Aviso: no se pudo sincronizar la paleta del login." >&2
  fi
fi
systemctl enable --now getty@tty2.service getty@tty3.service

# Retire only files installed by the old Aspire console greeter.
legacy_files=(
  /usr/local/bin/tuigreet-aspire
  /usr/local/bin/tuigreet-aspire-bin
  /etc/greetd/aspire-logo-large.txt
  "$ASSETS/aspire-logo-large.txt"
  "$ASSETS/retro82.psfu"
)
if grep -Fq '# Aspire Retro 82' /etc/tuigreet/config.toml 2>/dev/null; then
  legacy_files+=(/etc/tuigreet/config.toml)
fi
archive=
for file in "${legacy_files[@]}"; do
  [[ -f $file ]] || continue
  if [[ -z $archive ]]; then
    archive="$(mktemp -d /etc/greetd/aspire-console-retired.XXXXXX)"
  fi
  mkdir -p -- "$archive${file%/*}"
  mv -- "$file" "$archive$file"
done
if [[ -n $archive ]]; then
  systemctl daemon-reload
  printf 'Archivos del greeter anterior archivados en %s\n' "$archive"
fi

echo "Login Aspire Wayland instalado. Consola disponible con Ctrl+Alt+F2."
