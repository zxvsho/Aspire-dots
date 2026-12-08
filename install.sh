#!/usr/bin/env bash
# ============================================================================
# Aspire Dots — instalador para Arch Linux y CachyOS
#
#   ./install.sh                 instalación completa
#   ./install.sh --skip-packages no instala paquetes (solo configs y build)
#   ./install.sh --skip-backup   no crea copia de seguridad
#   ./install.sh --skip-restore  no copia config/ ni dots/ a ~
#   ./install.sh --skip-build    no instala las apps Aspire
#   ./install.sh --from-source   compila las apps en vez de descargarlas
#   ./install.sh --version v0.2  usa una versión concreta de los binarios
#   ./install.sh --prune-apps    borra apps locales que ya no están en el repo
#   ./install.sh --skip-path     no toca ~/.local/bin ni el PATH
#   ./install.sh --dry-run       muestra lo que haría sin ejecutar
# ============================================================================

set -uo pipefail

REPO_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=dots/scripts/lib.sh
source "$REPO_DIR/dots/scripts/lib.sh"

SKIP_PACKAGES=0
SKIP_BACKUP=0
SKIP_RESTORE=0
SKIP_BUILD=0
SKIP_PATH=0
FROM_SOURCE=0
PRUNE_APPS=0
ASPIRE_BACKUP_DIR=""

usage() {
  printf 'Uso: %s [opciones]\n\n' "$0"
  printf '  --skip-packages  No instala paquetes de pacman ni de AUR\n'
  printf '  --skip-backup    No crea copia de seguridad en ~/.aspire-backup\n'
  printf '  --skip-restore   No copia config/ ni dots/ a ~\n'
  printf '  --skip-build     No instala las apps Aspire\n'
  printf '  --from-source    Compila las apps en vez de descargar binarios\n'
  printf '  --version TAG    Versión del release a descargar (por defecto: latest)\n'
  printf '  --prune-apps     Borra apps/binarios locales que ya no están en el repo\n'
  printf '  --skip-path      No enlaza binarios ni modifica el PATH\n'
  printf '  --dry-run        Muestra las acciones sin ejecutarlas\n'
  printf '  -h, --help       Muestra esta ayuda\n'
}

while (($#)); do
  case "$1" in
    --skip-packages) SKIP_PACKAGES=1 ;;
    --skip-backup)   SKIP_BACKUP=1 ;;
    --skip-restore)  SKIP_RESTORE=1 ;;
    --skip-build)    SKIP_BUILD=1 ;;
    --from-source)   FROM_SOURCE=1 ;;
    --version)
      shift
      (($#)) || { aspire_err "Falta el tag para --version."; exit 2; }
      ASPIRE_APPS_VERSION="$1"
      ;;
    --prune-apps)    PRUNE_APPS=1 ;;
    --skip-path)     SKIP_PATH=1 ;;
    --dry-run)       DRY_RUN=1 ;;
    -h|--help)       usage; exit 0 ;;
    *) aspire_err "Opción desconocida: $1"; usage >&2; exit 2 ;;
  esac
  shift
done

ASPIRE_PREFER_SOURCE="$FROM_SOURCE"

aspire_require_arch

aspire_step "Aspire Dots — instalación"
aspire_info "Repo: $REPO_DIR"
aspire_info "Destino: $HOME"

# ---------------------------------------------------------------------------
# 1. Copia de seguridad
# ---------------------------------------------------------------------------
if [[ "$SKIP_BACKUP" == 0 ]]; then
  aspire_backup
else
  aspire_info "Copia de seguridad omitida"
fi

# ---------------------------------------------------------------------------
# 2. Paquetes
# ---------------------------------------------------------------------------
if [[ "$SKIP_PACKAGES" == 0 ]]; then
  aspire_sync_repo
  aspire_install_repo_packages "$REPO_DIR/packages/arch.txt" || \
    aspire_info "Se continúa con el resto de la instalación."

  if helper="$(aspire_ensure_aur_helper)"; then
    if [[ -n "$helper" ]]; then
      aspire_install_aur_packages "$REPO_DIR/packages/aur.txt" "$helper" || \
        aspire_info "Se continúa sin el resto de paquetes AUR."
    else
      aspire_fail "No se pudo preparar yay ni paru; se omiten los paquetes AUR."
    fi
  else
    aspire_fail "No se pudo preparar un helper de AUR; se omiten los paquetes AUR."
  fi

  aspire_verify_packages || \
    aspire_info "Se continúa; revisa los paquetes que falten antes de reiniciar."

  # Activar iwd como backend de red (impala) y desactivar NetworkManager.
  if command -v systemctl >/dev/null 2>&1; then
    sudo systemctl enable --now iwd >/dev/null 2>&1 || true
    sudo systemctl disable --now NetworkManager >/dev/null 2>&1 || true
  fi
else
  aspire_info "Instalación de paquetes omitida"
fi

# ---------------------------------------------------------------------------
# 3. Configuraciones
# ---------------------------------------------------------------------------
if [[ "$SKIP_RESTORE" == 0 ]]; then
  aspire_restore_configs "$REPO_DIR" "$PRUNE_APPS" || \
    aspire_info "Se continúa con el resto de la instalación."
else
  aspire_info "Restauración de configuraciones omitida"
fi

# ---------------------------------------------------------------------------
# 4. Instalar apps (binarios del release o compilación desde fuente)
# ---------------------------------------------------------------------------
if [[ "$SKIP_BUILD" == 0 ]]; then
  aspire_install_apps "$REPO_DIR/dots/aspire" "$HOME/.dots/bin" || \
    aspire_info "Se continúa con enlaces y PATH; revisa las apps que fallaron."
  aspire_step "Login Aspire Retro 82 (greetd)"
  if [[ "$DRY_RUN" == 1 ]]; then
    aspire_info "[dry-run] compilaría tuigreet y configuraría greetd"
  elif command -v greetd >/dev/null 2>&1; then
    if greeter="$("$REPO_DIR/dots/greetd/build.sh")"; then
      sudo "$REPO_DIR/dots/greetd/activate.sh" "$greeter" || \
        aspire_fail "No se pudo instalar el acceso de greetd."
    else
      aspire_fail "No se pudo compilar el greeter de Aspire."
    fi
  else
    aspire_fail "No está instalado greetd; se omite el greeter."
  fi
else
  aspire_info "Instalación de apps omitida"
fi

# ---------------------------------------------------------------------------
# 5. Enlaces y PATH
# ---------------------------------------------------------------------------
if [[ "$SKIP_PATH" == 0 ]]; then
  aspire_link_bins "$HOME/.dots/bin" || \
    aspire_info "Se continúa; algunos enlaces no se pudieron crear."
  aspire_install_desktop_assets "$HOME/.dots" || \
    aspire_info "Se continúa; revisa el lanzador de Loom."
  aspire_ensure_path || \
    aspire_info "Se continúa; revisa el PATH manualmente si hace falta."
else
  aspire_info "Enlaces y PATH omitidos"
fi

# ---------------------------------------------------------------------------
# 6. Resumen
# ---------------------------------------------------------------------------
aspire_lazyvim_note
# Preinstalar LazyVim (plugins) si nvim está disponible.
if [[ "$DRY_RUN" == 0 ]] && command -v nvim >/dev/null 2>&1; then
    aspire_step "Preinstalando LazyVim"
    nvim --headless "+Lazy! sync" +qa >/dev/null 2>&1 || true
fi

aspire_summary "$ASPIRE_BACKUP_DIR" || true

exit 0
