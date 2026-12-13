#!/usr/bin/env bash
# Opción de install.sh para el controlador de carga de Acer.
set -euo pipefail

source "$(dirname -- "${BASH_SOURCE[0]}")/../lib.sh"
aspire_step 'Controlador de carga Acer'
aspire_has_acer_battery_wmi ||
  aspire_die 'No se detectó el WMI de carga compatible en este equipo Acer.'

readonly UPSTREAM=https://github.com/frederik-h/acer-wmi-battery.git
readonly COMMIT=9f90d75cc9237aeed7964622d10dbdf4d2c7b518
readonly MODULE=acer-wmi-battery VERSION=git.${COMMIT:0:7}
readonly DEST="/usr/src/$MODULE-$VERSION"
skip_packages=${1:-0}
shopt -s nullglob
releases=()
declare -A headers=()
for file in /usr/lib/modules/*/pkgbase; do
  read -r package <"$file" || continue
  [[ "$package" =~ ^[a-zA-Z0-9._+-]+$ ]] || continue
  directory=${file%/pkgbase}
  releases+=("${directory##*/}")
  headers["$package-headers"]=1
done
((${#releases[@]} > 0)) || aspire_die 'No se encontraron kernels instalados.'

if [[ "$DRY_RUN" == 1 ]]; then
  if [[ "$skip_packages" == 0 ]]; then
    aspire_info "[dry-run] instalaría dkms y los headers: ${!headers[*]}"
  fi
  aspire_info "[dry-run] registraría $MODULE ($VERSION) en DKMS para: ${releases[*]}"
  aspire_info '[dry-run] configuraría la carga del módulo al arrancar'
  exit 0
fi

if [[ "$skip_packages" == 0 ]]; then
  sudo pacman -S --needed --noconfirm dkms git "${!headers[@]}"
fi
aspire_have dkms || aspire_die 'Falta dkms; instala las dependencias o quita --skip-packages.'
aspire_have git || aspire_die 'Falta git; instala las dependencias o quita --skip-packages.'

target_kernels=()
for release in "${releases[@]}"; do
  if [[ -f "/usr/lib/modules/$release/build/Makefile" ]]; then
    target_kernels+=("$release")
  else
    aspire_warn "Faltan los headers de $release."
  fi
done
((${#target_kernels[@]} > 0)) || aspire_die 'No hay kernels con headers disponibles.'

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git -C "$work" init -q
git -C "$work" fetch -q --depth 1 "$UPSTREAM" "$COMMIT"
git -C "$work" checkout -q --detach "$COMMIT"

# Solo el código fuente del commit fijado; DKMS selecciona el árbol de cada kernel.
printf 'obj-m += acer-wmi-battery.o\n' >"$work/Makefile"
{
  printf 'PACKAGE_NAME="%s"\nPACKAGE_VERSION="%s"\n' "$MODULE" "$VERSION"
  cat <<'EOF'
BUILT_MODULE_NAME[0]="acer-wmi-battery"
DEST_MODULE_LOCATION[0]="/updates/dkms"
AUTOINSTALL="yes"
EOF
} >"$work/dkms.conf"
sudo install -d -m755 "$DEST"
sudo install -m644 "$work/acer-wmi-battery.c" "$work/Makefile" "$work/dkms.conf" "$DEST/"

for release in "${target_kernels[@]}"; do
  sudo dkms install -m "$MODULE" -v "$VERSION" -k "$release"
  modinfo -k "$release" "$MODULE" >/dev/null
done

printf '%s\n' "$MODULE" >"$work/modules-load.conf"
sudo install -Dm644 "$work/modules-load.conf" "/etc/modules-load.d/$MODULE.conf"
if modinfo "$MODULE" >/dev/null 2>&1; then
  sudo modprobe "$MODULE"
  if ! grep -qx '[01]' /sys/bus/wmi/drivers/acer-wmi-battery/health_mode; then
    aspire_die 'El módulo se cargó, pero el firmware no ofrece un modo de carga válido.'
  fi
  aspire_info 'Controlador cargado. Puedes activar el 80 % desde Tools → Límite de carga.'
else
  aspire_info 'Controlador instalado para el próximo arranque. Reinicia para cargarlo.'
fi
