#!/usr/bin/env bash
# ============================================================================
# Aspire Dots — helpers compartidos por install.sh y dots/build.sh
# No ejecuta nada por sí solo: solo define funciones.
# ============================================================================

# ---------------------------------------------------------------------------
# Salida
# ---------------------------------------------------------------------------
if [[ -t 1 ]]; then
  C_G='\033[0;32m'; C_Y='\033[1;33m'; C_R='\033[0;31m'; C_B='\033[1;34m'; C_N='\033[0m'
else
  C_G=''; C_Y=''; C_R=''; C_B=''; C_N=''
fi

aspire_step() { printf '\n%b==> %s%b\n' "$C_B" "$*" "$C_N" >&2; }
aspire_info() { printf '%b  ·%b %s\n' "$C_G" "$C_N" "$*" >&2; }
aspire_warn() { printf '%b  ! %s%b\n' "$C_Y" "$*" "$C_N" >&2; }
aspire_err()  { printf '%b  x %s%b\n' "$C_R" "$*" "$C_N" >&2; }
aspire_die()  { aspire_err "$*"; exit 1; }
aspire_have() { command -v "$1" >/dev/null 2>&1; }

# Registro de fallos recuperables: el instalador sigue y los resume al final.
ASPIRE_FAILURES=()
aspire_fail() {
  ASPIRE_FAILURES+=("$*")
  aspire_warn "$*"
}

DRY_RUN="${DRY_RUN:-0}"

aspire_run() {
  if [[ "$DRY_RUN" == 1 ]]; then
    printf '%b  [dry-run]%b %s\n' "$C_Y" "$C_N" "$*"
  else
    "$@"
  fi
}

# ---------------------------------------------------------------------------
# Comprobaciones del sistema
# ---------------------------------------------------------------------------
aspire_require_arch() {
  [[ $EUID -ne 0 ]] || aspire_die "No ejecutes este script como root."
  [[ -f /etc/arch-release ]] || aspire_die "Este instalador es para Arch Linux / CachyOS (no se encontró /etc/arch-release)."
  aspire_have pacman || aspire_die "No se encontró pacman."
}

aspire_has_acer_battery_wmi() {
  [[ "$(cat /sys/class/dmi/id/sys_vendor 2>/dev/null)" == Acer ]] &&
    compgen -G '/sys/bus/wmi/devices/79772EC5-04B1-4BFD-843C-61E7F77B6CC9-*' >/dev/null
}

# ---------------------------------------------------------------------------
# Listas de paquetes
# ---------------------------------------------------------------------------
aspire_read_list() {
  local file=$1
  [[ -f "$file" ]] || { aspire_warn "No existe la lista de paquetes: $file"; return 0; }
  sed -e 's/#.*//' -e 's/[[:space:]]//g' "$file" | grep -v '^$'
}

# ---------------------------------------------------------------------------
# Paquetes oficiales (Arch / CachyOS)
# ---------------------------------------------------------------------------
aspire_sync_repo() {
  aspire_step "Actualizando índices y sistema (pacman -Syu)"
  if aspire_run sudo pacman -Syu --noconfirm; then
    return 0
  fi

  aspire_fail "pacman -Syu falló; intentando refrescar el llavero y continuar."
  aspire_run sudo pacman -Sy --noconfirm archlinux-keyring 2>/dev/null || true
  aspire_run sudo pacman -Syu --noconfirm || \
    aspire_fail "pacman -Syu sigue fallando; se intentarán los paquetes uno a uno."
  return 0
}

aspire_install_repo_packages() {
  local file=$1
  local -a pkgs=() pending=()
  mapfile -t pkgs < <(aspire_read_list "$file")
  ((${#pkgs[@]})) || return 0

  # Pacman ya conoce los instalados: no hace falta volver a pedirlos.
  mapfile -t pending < <(pacman -T "${pkgs[@]}" 2>/dev/null)
  if ((${#pending[@]} == 0)); then
    aspire_info "Paquetes oficiales ya instalados (${#pkgs[@]})."
    return 0
  fi
  pkgs=("${pending[@]}")

  aspire_step "Paquetes oficiales (${#pkgs[@]})"
  if aspire_run sudo pacman -S --needed --noconfirm "${pkgs[@]}"; then
    return 0
  fi

  aspire_warn "La instalación conjunta falló; reintentando uno a uno..."
  local p
  local -a failed=()
  for p in "${pkgs[@]}"; do
    aspire_run sudo pacman -S --needed --noconfirm "$p" || failed+=("$p")
  done
  if ((${#failed[@]})); then
    aspire_fail "No se pudieron instalar paquetes oficiales: ${failed[*]}"
    return 1
  fi
}

# ---------------------------------------------------------------------------
# AUR: detectar yay/paru o construir paru
# ---------------------------------------------------------------------------
aspire_detect_aur_helper() {
  local h
  for h in paru yay; do
    if aspire_have "$h"; then
      printf '%s\n' "$h"
      return 0
    fi
  done
  return 1
}

aspire_build_paru() {
  aspire_step "No hay yay ni paru: construyendo paru desde AUR"
  if [[ "$DRY_RUN" == 1 ]]; then
    aspire_info "[dry-run] clonaría y construiría paru"
    printf 'paru\n'
    return 0
  fi
  aspire_have makepkg || { aspire_fail "makepkg no está disponible (instala base-devel); se omiten los paquetes AUR."; return 1; }
  aspire_have git || { aspire_fail "git no está disponible; se omiten los paquetes AUR."; return 1; }

  local tmp
  tmp="$(mktemp -d)"

  # paru-bin evita compilar; si falla, se compila paru desde fuente.
  if aspire_run git clone --depth 1 https://aur.archlinux.org/paru-bin.git "$tmp/paru-bin"; then
    if (cd "$tmp/paru-bin" && aspire_run makepkg -si --noconfirm); then
      rm -rf "$tmp"
      printf 'paru\n'
      return 0
    fi
  fi

  aspire_warn "paru-bin falló; intentando compilar paru desde fuente..."
  rm -rf "$tmp/paru-bin"
  if aspire_run git clone --depth 1 https://aur.archlinux.org/paru.git "$tmp/paru"; then
    if (cd "$tmp/paru" && aspire_run makepkg -si --noconfirm); then
      rm -rf "$tmp"
      printf 'paru\n'
      return 0
    fi
  fi

  rm -rf "$tmp"
  return 1
}

aspire_ensure_aur_helper() {
  local helper
  if helper="$(aspire_detect_aur_helper)"; then
    aspire_info "AUR helper detectado: $helper"
    printf '%s\n' "$helper"
    return 0
  fi
  aspire_build_paru
}

aspire_install_aur_packages() {
  local file=$1 helper=$2
  local -a pkgs=() pending=()
  mapfile -t pkgs < <(aspire_read_list "$file")
  ((${#pkgs[@]})) || return 0

  # Los paquetes AUR también quedan en la base local de pacman.
  mapfile -t pending < <(pacman -T "${pkgs[@]}" 2>/dev/null)
  if ((${#pending[@]} == 0)); then
    aspire_info "Paquetes AUR ya instalados (${#pkgs[@]})."
    return 0
  fi
  pkgs=("${pending[@]}")

  aspire_step "Paquetes AUR (${#pkgs[@]}) con $helper"
  if aspire_run "$helper" -S --needed --noconfirm "${pkgs[@]}"; then
    return 0
  fi

  aspire_warn "La instalación conjunta AUR falló; reintentando uno a uno..."
  local p
  local -a failed=()
  for p in "${pkgs[@]}"; do
    aspire_run "$helper" -S --needed --noconfirm "$p" || failed+=("$p")
  done
  if ((${#failed[@]})); then
    aspire_fail "No se pudieron instalar paquetes AUR: ${failed[*]}"
    return 1
  fi
}

# ---------------------------------------------------------------------------
# Verificación de paquetes críticos
# ---------------------------------------------------------------------------
aspire_verify_packages() {
  local p
  local -a missing=()
  if [[ "$DRY_RUN" == 1 ]]; then
    aspire_info "[dry-run] verificaría paquetes críticos"
    return 0
  fi
  local -a critical=(
    mangowm waybar swaybg neovim rofi fuzzel mako foot rio yazi imv
    gtk4 gtk4-layer-shell gdk-pixbuf2 pkgconf rust poppler ffmpegthumbnailer
    cliphist tinty-git wlogout xfce-polkit ttf-ms-fonts oh-my-posh-bin
  )
  for p in "${critical[@]}"; do
    pacman -Q "$p" >/dev/null 2>&1 || missing+=("$p")
  done
  if ((${#missing[@]})); then
    aspire_fail "Faltan paquetes críticos: ${missing[*]}"
    return 1
  fi
  aspire_info "Paquetes críticos verificados."
}

# ---------------------------------------------------------------------------
# Copia de seguridad
# ---------------------------------------------------------------------------
aspire_backup() {
  local dest
  dest="$HOME/.aspire-backup/$(date +%Y%m%d-%H%M%S)"
  ASPIRE_BACKUP_DIR="$dest"
  aspire_step "Copia de seguridad en $dest"

  if [[ "$DRY_RUN" == 1 ]]; then
    aspire_run mkdir -p "$dest"
    return 0
  fi

  if ! mkdir -p "$dest"; then
    ASPIRE_BACKUP_DIR=""
    aspire_fail "No se pudo crear $dest; se continúa sin copia de seguridad."
    return 1
  fi
  local item
  for item in .config .dots .zshrc .bashrc .bash_profile .gitconfig; do
    [[ -e "$HOME/$item" ]] || continue
    cp -a "$HOME/$item" "$dest/" || aspire_fail "No se pudo copiar ~/$item al respaldo."
  done
  aspire_info "Respaldo listo: $dest"
}

# ---------------------------------------------------------------------------
# Restaurar configuraciones del repo
# ---------------------------------------------------------------------------
# El repo se creó con la cuenta /home/miguel. Al instalar en otra cuenta hay que
# reescribir esa ruta en los textos y enlaces copiados (nunca en binarios).
aspire_rewrite_home() {
  local path=$1 file link new_home
  [[ "$HOME" != "/home/miguel" ]] || return 0
  new_home=$(printf '%s' "$HOME" | sed 's/[\\|&]/\\&/g')
  while IFS= read -r -d '' file; do
    if [[ -L "$file" ]]; then
      link=$(readlink -- "$file") || continue
      [[ "$link" == *"/home/miguel"* ]] || continue
      ln -sfn -- "${link//\/home\/miguel/$HOME}" "$file"
    elif grep -Iq . -- "$file" 2>/dev/null; then
      sed -i "s|/home/miguel|$new_home|g" -- "$file"
    fi
  done < <(find "$path" \( -type f -size -2M -o -type l \) -print0 2>/dev/null)
}

aspire_restore_configs() {
  local repo=$1 prune=${2:-0}
  local rc=0
  aspire_step "Restaurando configuraciones"

  aspire_run mkdir -p "$HOME/.config" "$HOME/.dots" || {
    aspire_fail "No se pudieron crear ~/.config o ~/.dots."
    return 1
  }

  # cp -a mezcla y no borra: las apps eliminadas del repo seguirían en ~/.dots.
  # --prune-apps hace una sincronización limpia de apps y binarios.
  if [[ "$prune" == 1 ]]; then
    aspire_info "Eliminando apps y binarios locales para sincronizar con el repo."
    if ! aspire_run rm -rf "$HOME/.dots/aspire" "$HOME/.dots/bin"; then
      aspire_fail "No se pudieron limpiar ~/.dots/aspire y ~/.dots/bin."
      rc=1
    fi
  fi

  if [[ -d "$repo/config" ]]; then
    if aspire_install_tree "$repo/config" "$HOME/.config" "config/"; then
      :
    else
      aspire_fail "No se pudo copiar config/ a ~/.config."
      rc=1
    fi
  fi

  if [[ -d "$repo/dots" ]]; then
    if aspire_install_tree "$repo/dots" "$HOME/.dots" "dots/"; then
      :
    else
      aspire_fail "No se pudo copiar dots/ a ~/.dots."
      rc=1
    fi
  fi

  local f
  for f in .zshrc .bashrc .bash_profile .gitconfig; do
    [[ -f "$repo/$f" ]] || continue
    if aspire_run cp -a "$repo/$f" "$HOME/$f"; then
      [[ "$DRY_RUN" == 1 ]] || aspire_rewrite_home "$HOME/$f"
      aspire_info "$f  ->  ~/"
    else
      aspire_fail "No se pudo copiar $f a ~/."
      rc=1
    fi
  done
  return "$rc"
}

# Copia un árbol pasando antes por un directorio temporal para reescribir las
# rutas de la cuenta original sin tocar el repo.
aspire_install_tree() {
  local source=$1 destination=$2 label=$3
  local stage status
  if [[ "$DRY_RUN" == 1 ]]; then
    aspire_run cp -a "$source/." "$destination/"
    aspire_info "$label  ->  ${destination/#$HOME/~}"
    return 0
  fi
  stage=$(mktemp -d) || {
    aspire_fail "No se pudo crear un directorio temporal."
    return 1
  }
  if ! cp -a "$source/." "$stage/"; then
    rm -rf "$stage"
    return 1
  fi
  aspire_rewrite_home "$stage"
  mkdir -p "$destination" || {
    rm -rf "$stage"
    return 1
  }
  cp -a "$stage/." "$destination/"
  status=$?
  rm -rf "$stage"
  if [[ "$status" == 0 ]]; then
    aspire_info "$label  ->  ${destination/#$HOME/~}"
  fi
  return "$status"
}

# ---------------------------------------------------------------------------
# Apps Aspire: binarios precompilados y compilación
# ---------------------------------------------------------------------------
ASPIRE_LIB_CRATES=(core graph)
ASPIRE_APPS_REPO="${ASPIRE_APPS_REPO:-zxvsho/Aspire-dots}"
ASPIRE_APPS_VERSION="${ASPIRE_APPS_VERSION:-latest}"
ASPIRE_PREFER_SOURCE="${ASPIRE_PREFER_SOURCE:-0}"
ASPIRE_FORCE_APPS="${ASPIRE_FORCE_APPS:-0}"

aspire_is_lib_crate() {
  local app=$1 c
  for c in "${ASPIRE_LIB_CRATES[@]}"; do
    [[ "$app" == "$c" ]] && return 0
  done
  return 1
}

# Nombre del tarball publicado en GitHub Releases para esta arquitectura.
# Devuelve 1 si no hay binarios para la arquitectura actual.
aspire_apps_asset_name() {
  local arch
  arch="$(uname -m 2>/dev/null || printf 'unknown')"
  case "$arch" in
    x86_64|amd64) printf 'aspire-apps-x86_64-linux' ;;
    *) return 1 ;;
  esac
}

aspire_download() {
  local url=$1 dest=$2
  if aspire_have curl; then
    curl -fL --retry 3 --connect-timeout 15 --progress-bar -o "$dest" "$url"
  elif aspire_have wget; then
    wget -q --show-progress -O "$dest" "$url"
  else
    return 1
  fi
}

# Descarga el tarball de binarios del release y copia a stage_dir las apps
# pedidas. Devuelve 1 (sin abortar) si no se puede usar el precompilado, para
# que el llamador pueda recurrir a la compilación desde fuente.
aspire_fetch_apps() {
  local stage_dir=$1 filter=${2:-all}
  local base asset url sha_url tmp bin name found=0 rc=0 version
  version="$ASPIRE_APPS_VERSION"

  if [[ "$ASPIRE_PREFER_SOURCE" == 1 ]]; then
    return 1
  fi
  if ! base="$(aspire_apps_asset_name)"; then
    aspire_warn "No hay binarios precompilados para $(uname -m 2>/dev/null || printf 'esta arquitectura'); se compilará desde fuente."
    return 1
  fi
  if ! aspire_have tar; then
    aspire_warn "tar no está disponible; se compilará desde fuente."
    return 1
  fi
  if ! aspire_have curl && ! aspire_have wget; then
    aspire_warn "No hay curl ni wget; se compilará desde fuente."
    return 1
  fi

  asset="$base.tar.gz"
  sha_url="$base.sha256"
  if [[ "$version" == "latest" ]]; then
    url="https://github.com/$ASPIRE_APPS_REPO/releases/latest/download/$asset"
    sha_url="https://github.com/$ASPIRE_APPS_REPO/releases/latest/download/$base.sha256"
  else
    url="https://github.com/$ASPIRE_APPS_REPO/releases/download/$version/$asset"
    sha_url="https://github.com/$ASPIRE_APPS_REPO/releases/download/$version/$base.sha256"
  fi

  aspire_step "Binarios precompilados ($version)"
  if [[ "$DRY_RUN" == 1 ]]; then
    aspire_info "[dry-run] descargaría $url"
    return 1
  fi

  tmp="$(mktemp -d)" || {
    aspire_warn "No se pudo crear un directorio temporal; se compilará desde fuente."
    return 1
  }

  if ! aspire_download "$url" "$tmp/$asset"; then
    aspire_warn "No se pudo descargar $asset; se compilará desde fuente."
    rm -rf "$tmp"
    return 1
  fi

  if ! mkdir -p "$tmp/out" || ! tar -xzf "$tmp/$asset" -C "$tmp/out"; then
    aspire_warn "No se pudo extraer $asset; se compilará desde fuente."
    rm -rf "$tmp"
    return 1
  fi

  if aspire_have sha256sum && aspire_download "$sha_url" "$tmp/$base.sha256" 2>/dev/null; then
    if ! (cd "$tmp/out" && sha256sum -c "$tmp/$base.sha256" >/dev/null 2>&1); then
      aspire_warn "La suma SHA-256 de $asset no coincide; se compilará desde fuente."
      rm -rf "$tmp"
      return 1
    fi
  fi

  for bin in "$tmp/out"/*; do
    [[ -f "$bin" ]] || continue
    name="$(basename "$bin")"
    [[ "$filter" == "all" || "$name" == "$filter" ]] || continue
    if [[ -x "$stage_dir/$name" ]] && cmp -s "$bin" "$stage_dir/$name"; then
      found=1
      continue
    fi
    if install -Dm755 "$bin" "$stage_dir/$name"; then
      aspire_info "Descargado: $stage_dir/$name"
      found=1
    else
      aspire_fail "No se pudo copiar $name a $stage_dir."
      rc=1
      break
    fi
  done
  rm -rf "$tmp"

  if [[ "$filter" != "all" && "$found" == 0 ]]; then
    aspire_warn "El release no incluye '$filter'; se compilará desde fuente."
    return 1
  fi
  if [[ "$rc" == 0 && "$found" == 1 ]]; then
    return 0
  fi
  return 1
}

# Todas las apps (sin contar las librerías) ya tienen binario instalado.
aspire_apps_installed() {
  local apps_dir=$1 stage_dir=$2 marker=$2/.aspire-apps
  local version line
  # Con "latest" solo se sabría si hay una versión nueva consultando la red:
  # se descarga igualmente y el bucle de copia solo reemplaza lo que cambió.
  [[ "$ASPIRE_APPS_VERSION" != "latest" ]] || return 1
  [[ -f "$marker" ]] || return 1
  version=$(sed -n 's/^version=//p' "$marker")
  [[ "$version" == "$ASPIRE_APPS_VERSION" ]] || return 1
  while IFS= read -r line; do
    [[ -z "$line" || "$line" == version=* ]] && continue
    [[ -x "$stage_dir/$line" ]] || return 1
  done <"$marker"
  return 0
}

aspire_record_apps() {
  local apps_dir=$1 stage_dir=$2 marker=$2/.aspire-apps dir app
  {
    printf 'version=%s\n' "$ASPIRE_APPS_VERSION"
    for dir in "$apps_dir"/*/; do
      [[ -f "$dir/Cargo.toml" ]] || continue
      app="$(basename "$dir")"
      aspire_is_lib_crate "$app" && continue
      [[ -x "$stage_dir/$app" ]] && printf '%s\n' "$app"
    done
  } >"$marker" 2>/dev/null || true
}

# Intenta binarios precompilados y compila las apps que falten en el release.
aspire_install_apps() {
  local apps_dir=$1 stage_dir=$2 filter=${3:-all}
  local rc=0
  if [[ "$filter" == "all" && "$ASPIRE_PREFER_SOURCE" == 0 &&
        "$ASPIRE_FORCE_APPS" == 0 && "$DRY_RUN" == 0 ]] &&
     aspire_apps_installed "$apps_dir" "$stage_dir"; then
    aspire_info "Apps Aspire ya instaladas en $stage_dir; se omite la descarga y compilación."
    return 0
  fi
  if aspire_fetch_apps "$stage_dir" "$filter"; then
    if [[ "$filter" != "all" ]]; then
      return 0
    fi

    local dir app
    local -a missing=()
    for dir in "$apps_dir"/*/; do
      [[ -f "$dir/Cargo.toml" ]] || continue
      app="$(basename "$dir")"
      aspire_is_lib_crate "$app" && continue
      [[ -x "$stage_dir/$app" ]] || missing+=("$app")
    done

    if ((${#missing[@]})); then
      aspire_warn "El release no incluye: ${missing[*]}; compilando solo esas apps."
      for app in "${missing[@]}"; do
        aspire_build_apps "$apps_dir" "$stage_dir" "$app" || rc=1
      done
    fi
  else
    aspire_build_apps "$apps_dir" "$stage_dir" "$filter" || rc=1
  fi

  if [[ "$rc" == 0 && "$filter" == "all" && "$DRY_RUN" == 0 ]]; then
    aspire_record_apps "$apps_dir" "$stage_dir"
  fi
  return "$rc"
}

aspire_build_apps() {
  local apps_dir=$1 stage_dir=$2 filter=${3:-all}
  aspire_step "Compilando apps Aspire"

  if ! aspire_have cargo; then
    aspire_fail "cargo no está instalado (paquete rust); se omiten las apps Aspire."
    return 1
  fi
  if [[ ! -d "$apps_dir" ]]; then
    aspire_fail "No existe el directorio de apps: $apps_dir"
    return 1
  fi

  local dir app bin json
  local -a built=() failed=()

  for dir in "$apps_dir"/*/; do
    [[ -d "$dir" ]] || continue
    app="$(basename "$dir")"
    [[ -f "$dir/Cargo.toml" ]] || continue
    if [[ "$filter" != "all" && "$app" != "$filter" ]]; then
      continue
    fi

    if aspire_is_lib_crate "$app"; then
      aspire_info "Saltando $app (librería compartida)"
      continue
    fi

    if [[ "$DRY_RUN" == 1 ]]; then
      aspire_info "[dry-run] compilaría $app"
      built+=("$app")
      continue
    fi

    aspire_info "Compilando $app..."
    json="$(mktemp)"
    # --message-format=json deja los binarios reales en "executable", así se
    # soportan workspaces (loom -> loom + loom-gui) y varios [[bin]] por crate.
    if ! cargo build --release --manifest-path "$dir/Cargo.toml" \
         --message-format=json >"$json"; then
      aspire_warn "Falló la compilación de $app; reintentando una vez..."
      if ! cargo build --release --manifest-path "$dir/Cargo.toml" \
           --message-format=json >"$json"; then
        rm -f "$json"
        aspire_fail "Falló la compilación de $app."
        failed+=("$app")
        continue
      fi
    fi

    local -a all_bins=() bins=()
    mapfile -t all_bins < <(
      sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' "$json" | sort -u
    )
    rm -f "$json"

    # Fallback para crates de un solo binario con el nombre del directorio.
    if ((${#all_bins[@]} == 0)) && [[ -x "$dir/target/release/$app" ]]; then
      all_bins=("$dir/target/release/$app")
    fi

    if ((${#all_bins[@]} == 0)); then
      aspire_fail "No se generó ningún binario en $app."
      failed+=("$app")
      continue
    fi

    # Igual que el workflow: se queda con el binario principal y sus variantes
    # (loom, loom-gui), no con utilidades internas como headless_layout.
    local base
    for bin in "${all_bins[@]}"; do
      base="$(basename "$bin")"
      if [[ "$base" == "$app" || "$base" == "$app"-* ]]; then
        bins+=("$bin")
      fi
    done
    if ((${#bins[@]} == 0)); then
      bins=("${all_bins[@]}")
    fi

    local ok=1
    for bin in "${bins[@]}"; do
      if install -Dm755 "$bin" "$stage_dir/$(basename "$bin")"; then
        aspire_info "Staging: $stage_dir/$(basename "$bin")"
        built+=("$(basename "$bin")")
      else
        aspire_fail "No se pudo copiar $(basename "$bin") a $stage_dir."
        ok=0
      fi
    done
    [[ "$ok" == 1 ]] || failed+=("$app")
  done

  if ((${#failed[@]})); then
    aspire_warn "Apps con problemas: ${failed[*]}"
  fi
  if ((${#built[@]})); then
    aspire_info "Apps compiladas: ${built[*]}"
  fi
  ((${#failed[@]} == 0))
}

# ---------------------------------------------------------------------------
# Enlaces y PATH
# ---------------------------------------------------------------------------
# Instala los .desktop e iconos que traen las propias apps (hoy, loom).
aspire_install_desktop_assets() {
  local dots_dir=$1
  local assets="$dots_dir/aspire/loom/assets"
  [[ -d "$assets" ]] || return 0

  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  local apps_dir="$data/applications"
  local icons_dir="$data/icons/hicolor"
  local rc=0 pair src dest

  aspire_step "Instalando lanzador e iconos"
  for pair in \
    "loom.desktop:$apps_dir/loom.desktop" \
    "loom.svg:$icons_dir/scalable/apps/loom.svg" \
    "loom-symbolic.svg:$icons_dir/symbolic/apps/loom-symbolic.svg"; do
    src="$assets/${pair%%:*}"
    dest="${pair#*:}"
    [[ -f "$src" ]] || continue
    if aspire_run install -Dm644 "$src" "$dest"; then
      aspire_info "$(basename "$dest")"
    else
      aspire_fail "No se pudo instalar $(basename "$dest")."
      rc=1
    fi
  done

  if [[ "$DRY_RUN" != 1 ]]; then
    if aspire_have gtk-update-icon-cache; then
      aspire_run gtk-update-icon-cache -f -t "$icons_dir" >/dev/null 2>&1 || true
    fi
    if aspire_have update-desktop-database; then
      aspire_run update-desktop-database "$apps_dir" >/dev/null 2>&1 || true
    fi
  fi
  return "$rc"
}

aspire_link_bins() {
  local stage_dir=$1
  local rc=0
  aspire_step "Enlazando binarios en ~/.local/bin"
  if ! aspire_run mkdir -p "$HOME/.local/bin"; then
    aspire_fail "No se pudo crear ~/.local/bin."
    return 1
  fi

  local bin app
  for bin in "$stage_dir"/*; do
    [[ -f "$bin" && -x "$bin" ]] || continue
    app="$(basename "$bin")"
    if aspire_run ln -sfn "$bin" "$HOME/.local/bin/$app"; then
      aspire_info "$app"
    else
      aspire_fail "No se pudo enlazar $app en ~/.local/bin."
      rc=1
    fi
  done
  # El nombre público de la TUI, conservando el ejecutable anterior.
  if [[ -x "$stage_dir/aspire-tui" && ! -e "$stage_dir/aspire-tools" ]]; then
    if ! aspire_run ln -sfn "$stage_dir/aspire-tui" "$HOME/.local/bin/aspire-tools"; then
      aspire_fail "No se pudo enlazar aspire-tools en ~/.local/bin."
      rc=1
    fi
  fi
  return "$rc"
}

aspire_ensure_path() {
  aspire_step "Asegurando PATH (~/.local/bin y ~/.dots/bin)"
  local marker='# >>> aspire path >>>'
  local endmark='# <<< aspire path <<<'
  local rc=0
  local rcfile

  for rcfile in "$HOME/.zshrc" "$HOME/.bashrc"; do
    if [[ "$DRY_RUN" == 1 ]]; then
      aspire_run bash -c "grep -qF '$marker' '$rcfile' || printf '%s\\n' '$marker' >> '$rcfile'"
      continue
    fi
    [[ -f "$rcfile" ]] || : >"$rcfile"
    if ! grep -qF "$marker" "$rcfile"; then
      if {
        printf '\n%s\n' "$marker"
        printf 'case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) export PATH="$HOME/.local/bin:$PATH" ;; esac\n'
        printf 'case ":$PATH:" in *":$HOME/.dots/bin:"*) ;; *) export PATH="$HOME/.dots/bin:$PATH" ;; esac\n'
        printf '%s\n' "$endmark"
      } >>"$rcfile"; then
        aspire_info "PATH añadido a $rcfile"
      else
        aspire_fail "No se pudo actualizar $rcfile con el PATH."
        rc=1
      fi
    else
      aspire_info "PATH ya presente en $rcfile"
    fi
  done
  return "$rc"
}

# ---------------------------------------------------------------------------
# LazyVim
# ---------------------------------------------------------------------------
aspire_lazyvim_note() {
  aspire_step "Neovim / LazyVim"
  aspire_info "LazyVim se instala solo en el primer arranque de nvim."
  aspire_info "Abre nvim una vez con conexión a internet y espera a que termine."
}

# ---------------------------------------------------------------------------
# Resumen
# ---------------------------------------------------------------------------
aspire_summary() {
  local backup=${1:-}
  aspire_step "Listo"
  if [[ -n "$backup" ]]; then
    aspire_info "Respaldo: $backup"
  fi
  aspire_info "Cierra sesión y vuelve a entrar para recargar PATH y servicios."
  aspire_info "Fondo de pantalla por defecto: swaybg (gestionado por aspire-bg)."
  aspire_info "Primer arranque de nvim: LazyVim se descarga automáticamente."

  if ((${#ASPIRE_FAILURES[@]})); then
    aspire_step "Avisos de la instalación"
    local f
    for f in "${ASPIRE_FAILURES[@]}"; do
      aspire_warn "$f"
    done
    aspire_info "La instalación terminó, pero revisa los avisos anteriores."
    return 1
  fi

  aspire_info "Instalación completada sin errores."
  return 0
}
