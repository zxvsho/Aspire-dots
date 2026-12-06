#!/usr/bin/env bash
# ============================================================================
# Aspire Dots — compilador / instalador de apps
#
#   ./build.sh                 compila todas las apps y las deja en ~/.dots/bin
#   ./build.sh aspire-menu     compila solo una app
#   ./build.sh --prebuilt      descarga el binario del release (sin compilar)
#   ./build.sh --version v0.2  usa una versión concreta del release
#   ./build.sh --no-link       no recrea los enlaces de ~/.local/bin
#   ./build.sh --dry-run       muestra lo que haría sin compilar
# ============================================================================

set -uo pipefail

DOTS_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib.sh
source "$DOTS_DIR/scripts/lib.sh"

usage() {
  printf 'Uso: %s [app|all] [--prebuilt] [--version TAG] [--no-link] [--dry-run]\n' "$0"
  printf '\n'
  printf '  app        Nombre de la app (aspire-bg, aspire-menu, ...)\n'
  printf '  all        Todas las apps (por defecto)\n'
  printf '  --prebuilt Descarga los binarios del release en vez de compilar\n'
  printf '  --version  Versión del release (por defecto: latest)\n'
  printf '  --no-link  No recrea los enlaces en ~/.local/bin\n'
  printf '  --dry-run  Muestra las acciones sin ejecutarlas\n'
  printf '\n'
  printf 'Apps disponibles:\n'
  local dir app
  for dir in "$DOTS_DIR"/aspire/*/; do
    [[ -f "$dir/Cargo.toml" ]] || continue
    app="$(basename "$dir")"
    aspire_is_lib_crate "$app" && continue
    printf '  - %s\n' "$app"
  done
}

TARGET="all"
LINK=1
# build.sh compila desde fuente por defecto; --prebuilt usa el release.
ASPIRE_PREFER_SOURCE=1

while (($#)); do
  case "$1" in
    --prebuilt) ASPIRE_PREFER_SOURCE=0 ;;
    --from-source) ASPIRE_PREFER_SOURCE=1 ;;
    --version)
      shift
      (($#)) || { aspire_err "Falta el tag para --version."; exit 2; }
      ASPIRE_APPS_VERSION="$1"
      ;;
    --no-link) LINK=0 ;;
    --dry-run) DRY_RUN=1 ;;
    -h|--help) usage; exit 0 ;;
    -*) usage >&2; exit 2 ;;
    *)
      [[ "$TARGET" == "all" ]] || { aspire_err "Solo puedes indicar una app."; exit 2; }
      TARGET="$1"
      ;;
  esac
  shift
done

if [[ "$TARGET" != "all" && ! -f "$DOTS_DIR/aspire/$TARGET/Cargo.toml" ]]; then
  aspire_die "No existe la app '$TARGET' en $DOTS_DIR/aspire"
fi

if ! aspire_install_apps "$DOTS_DIR/aspire" "$DOTS_DIR/bin" "$TARGET"; then
  aspire_err "Una o más apps no se pudieron instalar."
  exit 1
fi

if [[ "$LINK" == 1 && "$DRY_RUN" != 1 ]]; then
  aspire_link_bins "$DOTS_DIR/bin"
  aspire_install_desktop_assets "$DOTS_DIR"
fi

aspire_info "Binarios staged en $DOTS_DIR/bin"
