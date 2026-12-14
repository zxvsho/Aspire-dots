#!/usr/bin/env bash
# ============================================================================
# Sincroniza esta instalación con los cambios recientes del repo Aspire-dots.
#
#   sync-dotfiles.sh              actualiza desde origin/main
#   sync-dotfiles.sh --dry-run    muestra lo que haría sin escribir nada
#   sync-dotfiles.sh --repo DIR   usa un checkout local en vez de la caché
#   sync-dotfiles.sh --add-config  instala también configuraciones nuevas de ~/.config
#   sync-dotfiles.sh --verbose    lista cada archivo actualizado
#
# Usa un clon superficial en ~/.cache que solo descarga lo nuevo, y guarda un
# manifiesto con el contenido instalado: si modificaste un archivo, se
# conserva. Los archivos renombrados, movidos o eliminados en el repo se
# reflejan en la instalación (o se conservan si tenías cambios).
# ============================================================================

set -uo pipefail

REPO_URL=${ASPIRE_DOTS_URL:-https://github.com/zxvsho/Aspire-dots.git}
BRANCH=${ASPIRE_DOTS_BRANCH:-main}
CACHE_ROOT=${XDG_CACHE_HOME:-$HOME/.cache}/aspire-dots
CHECKOUT=${ASPIRE_DOTS_CHECKOUT:-$CACHE_ROOT/repo}
STATE=${XDG_STATE_HOME:-$HOME/.local/state}/aspire-dots
MANIFEST=$STATE/manifest.tsv
COMMIT_FILE=$STATE/commit

DRY_RUN=0
VERBOSE=0
ADD_CONFIG=0
LOCAL_REPO=""
WORKTREE=""
COMMIT=""

# Rutas que no se sincronizan automáticamente: el Manual instalado usa
# nombres sin número y aspire-bar/applied es estado generado.
EXCLUDED_PREFIXES=(
    "dots/Manual/"
    "config/aspire-bar/applied/"
)
SKIPPED_N=0

declare -A INSTALLED=()
declare -A NEW_TARGETS=()
declare -a SOURCES=()
declare -a PRESERVED=()
NEW_N=0
UPDATED_N=0
DELETED_N=0

info() { printf '  · %s\n' "$*"; }
warn() { printf '  ! %s\n' "$*" >&2; }
die() { printf '  x %s\n' "$*" >&2; exit 1; }

usage() {
    sed -n '3,14p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

while (($#)); do
    case "$1" in
        --dry-run) DRY_RUN=1 ;;
        --verbose) VERBOSE=1 ;;
        --add-config) ADD_CONFIG=1 ;;
        --repo)
            shift
            (($#)) || die "Falta la ruta para --repo."
            LOCAL_REPO=$1
            ;;
        -h|--help) usage; exit 0 ;;
        *) die "Opción desconocida: $1" ;;
    esac
    shift
done

for tool in git sha256sum install; do
    command -v "$tool" >/dev/null || die "Falta $tool."
done

# ---------------------------------------------------------------------------
# Origen: checkout local o clon superficial en caché
# ---------------------------------------------------------------------------
MANIFEST_READY=0
cleanup() {
    # Si se interrumpe a mitad, guarda lo ya aplicado para no perder el rastro.
    if ((MANIFEST_READY && !DRY_RUN)); then save_manifest; fi
    [[ -n "$WORKTREE" && "$WORKTREE" != "$CHECKOUT" ]] && rm -rf "$WORKTREE"
    return 0
}
trap cleanup EXIT

if [[ -n "$LOCAL_REPO" ]]; then
    [[ -d "$LOCAL_REPO/.git" ]] || die "$LOCAL_REPO no es un repositorio git."
    COMMIT=$(git -C "$LOCAL_REPO" rev-parse HEAD) || die "No se pudo leer HEAD."
    WORKTREE=$(mktemp -d "${TMPDIR:-/tmp}/aspire-sync.XXXXXX") || die "Sin espacio temporal."
    git -C "$LOCAL_REPO" archive HEAD | tar -x -C "$WORKTREE" || die "No se pudo extraer el repo."
    GIT_DIR=$LOCAL_REPO
else
    mkdir -p "$CACHE_ROOT" || die "No se pudo crear $CACHE_ROOT."
    if [[ ! -d "$CHECKOUT/.git" ]]; then
        info "Primera descarga del repositorio…"
        git clone --quiet --depth 1 --branch "$BRANCH" "$REPO_URL" "$CHECKOUT" ||
            die "No se pudo clonar $REPO_URL."
    fi
    git -C "$CHECKOUT" fetch --quiet --depth 1 origin "$BRANCH" ||
        die "No se pudo descargar la última versión."
    COMMIT=$(git -C "$CHECKOUT" rev-parse FETCH_HEAD) || die "No se pudo leer el commit."
    git -C "$CHECKOUT" checkout --quiet --force "$COMMIT" || die "No se pudo preparar el checkout."
    WORKTREE=$CHECKOUT
    GIT_DIR=$CHECKOUT
fi

# ---------------------------------------------------------------------------
# Rutas gestionadas: dots/ -> ~/.dots, config/ -> ~/.config
# ---------------------------------------------------------------------------
target_for() {
    case "$1" in
        dots/*)   printf '%s/.dots/%s' "$HOME" "${1#dots/}" ;;
        config/*) printf '%s/.config/%s' "$HOME" "${1#config/}" ;;
        .zshrc|.bashrc|.bash_profile|.gitconfig) printf '%s/%s' "$HOME" "$1" ;;
        *) return 1 ;;
    esac
}

excluded() {
    local prefix
    for prefix in "${EXCLUDED_PREFIXES[@]}"; do
        [[ "$1" == "$prefix"* ]] && return 0
    done
    return 1
}

mapfile -t SOURCES < <(git -C "$GIT_DIR" ls-tree -r --name-only "$COMMIT")
if ((${#SOURCES[@]} == 0)); then
    die "El repositorio no contiene archivos."
fi

# ---------------------------------------------------------------------------
# Estado de un archivo: f:<sha256>, l:<enlace> o missing
# ---------------------------------------------------------------------------
state_of() {
    local path=$1
    if [[ -L "$path" ]]; then
        printf 'l:%s' "$(readlink -- "$path")"
    elif [[ -f "$path" ]]; then
        printf 'f:%s' "$(sha256sum -- "$path" | cut -d' ' -f1)"
    elif [[ -e "$path" ]]; then
        printf 'other'
    else
        printf 'missing'
    fi
}

load_manifest() {
    [[ -f "$MANIFEST" ]] || return 0
    local target value
    while IFS=$'\t' read -r target value; do
        [[ -n "$target" && -n "$value" ]] && INSTALLED["$target"]=$value
    done <"$MANIFEST"
}

save_manifest() {
    ((DRY_RUN)) && return 0
    mkdir -p "$STATE" || return 1
    local target
    {
        for target in "${!INSTALLED[@]}"; do
            printf '%s\t%s\n' "$target" "${INSTALLED[$target]}"
        done | LC_ALL=C sort
    } >"$MANIFEST.tmp" && mv -f "$MANIFEST.tmp" "$MANIFEST"
}

trim_empty_dirs() {
    local dir=$1 root
    while [[ "$dir" == "$HOME/.dots/"* || "$dir" == "$HOME/.config/"* ]]; do
        for root in "$HOME/.dots" "$HOME/.config"; do
            [[ "$dir" == "$root" ]] && return 0
        done
        rmdir -- "$dir" 2>/dev/null || return 0
        dir=$(dirname -- "$dir")
    done
}

preserve() {
    PRESERVED+=("$1")
}

install_source() {
    local src=$1 target=$2 full=$WORKTREE/$1
    local dir
    dir=$(dirname -- "$target")
    if [[ ! -e "$full" && ! -L "$full" ]]; then
        warn "Falta $src en el checkout."
        return 1
    fi
    if ((DRY_RUN)); then
        info "[dry-run] $target"
    else
        mkdir -p -- "$dir" || return 1
        if [[ -L "$full" ]]; then
            local link
            link=$(readlink -- "$full")
            rm -f -- "$target" 2>/dev/null
            ln -s -- "$link" "$target" || return 1
        else
            local mode tmp
            mode=$(stat -c %a -- "$full")
            tmp=$(mktemp "$dir/.aspire-sync.XXXXXX") || return 1
            if ! install -m "$mode" -- "$full" "$tmp"; then
                rm -f -- "$tmp"
                return 1
            fi
            if ! mv -f -- "$tmp" "$target"; then
                rm -f -- "$tmp"
                return 1
            fi
        fi
    fi
    INSTALLED["$target"]=$(state_of "$full")
    return 0
}

remove_target() {
    local target=$1
    if ((DRY_RUN)); then
        info "[dry-run] eliminar $target"
    else
        rm -f -- "$target" || return 1
    fi
    trim_empty_dirs "$(dirname -- "$target")"
}

sync_one() {
    local src=$1 target=$2 current wanted recorded
    current=$(state_of "$target")
    wanted=$(state_of "$WORKTREE/$src")
    recorded=${INSTALLED[$target]:-}

    if [[ "$current" == missing ]]; then
        # No se crean configuraciones nuevas de ~/.config que nunca estuvieron
        # instaladas: se evita añadir apps o ajustes que el usuario no usa.
        if [[ -z "$recorded" && "$target" == "$HOME/.config/"* ]] && ((!ADD_CONFIG)); then
            ((SKIPPED_N++))
            return
        fi
        if install_source "$src" "$target"; then
            ((NEW_N++))
            ((VERBOSE)) && info "$target"
        fi
    elif [[ -n "$recorded" && "$current" == "$recorded" ]]; then
        if [[ "$current" != "$wanted" ]]; then
            if install_source "$src" "$target"; then
                ((UPDATED_N++))
                ((VERBOSE)) && info "$target"
            fi
        else
            INSTALLED["$target"]=$current
        fi
    elif [[ "$current" == "$wanted" ]]; then
        # Coincide con el repo: se adopta para futuras actualizaciones.
        INSTALLED["$target"]=$current
    else
        # Existe, difiere y no lo instaló esta herramienta (o lo editaste).
        preserve "$target"
    fi
}

drop_old() {
    local target=$1 current recorded
    current=$(state_of "$target")
    recorded=${INSTALLED[$target]:-}
    if [[ "$current" == missing ]]; then
        unset 'INSTALLED[$target]'
    elif [[ -n "$recorded" && "$current" == "$recorded" ]]; then
        if remove_target "$target"; then
            ((DELETED_N++))
            ((VERBOSE)) && info "eliminado $target"
        fi
        unset 'INSTALLED[$target]'
    else
        # Tenía cambios del usuario: se deja tal cual y pasa a ser suyo.
        preserve "$target"
        unset 'INSTALLED[$target]'
    fi
}

# ---------------------------------------------------------------------------
# Sincronización
# ---------------------------------------------------------------------------
mkdir -p "$STATE" || die "No se pudo crear $STATE."
exec 9>"$STATE/lock" || die "No se pudo abrir el bloqueo."
command -v flock >/dev/null && { flock -n 9 || die "Ya hay una actualización en curso."; }

load_manifest
MANIFEST_READY=1

if ((!DRY_RUN)) && [[ -f "$COMMIT_FILE" && "$(cat "$COMMIT_FILE")" == "$COMMIT" ]]; then
    printf '  · Ya estás en la última versión (%s).\n' "${COMMIT:0:7}"
fi

printf '  · Repo: %s\n' "$(git -C "$GIT_DIR" show -s --format='%h %s' "$COMMIT")"
echo

for src in "${SOURCES[@]}"; do
    target=$(target_for "$src") || continue
    if excluded "$src"; then
        # Deja de gestionarse sin tocar lo que ya hubiera en disco.
        unset 'INSTALLED[$target]'
        continue
    fi
    NEW_TARGETS["$target"]=1
    sync_one "$src" "$target"
done

for target in "${!INSTALLED[@]}"; do
    [[ -n "${NEW_TARGETS[$target]:-}" ]] && continue
    drop_old "$target"
done

save_manifest
if ((!DRY_RUN)); then
    printf '%s\n' "$COMMIT" >"$COMMIT_FILE"
fi

# ---------------------------------------------------------------------------
# Resumen
# ---------------------------------------------------------------------------
echo
printf '  Nuevos:       %d\n' "$NEW_N"
printf '  Actualizados: %d\n' "$UPDATED_N"
printf '  Eliminados:   %d\n' "$DELETED_N"
printf '  Conservados:  %d (tus cambios)\n' "${#PRESERVED[@]}"
((SKIPPED_N)) && printf '  Omitidos:     %d (config nueva; usa --add-config)\n' "$SKIPPED_N"
if ((${#PRESERVED[@]})); then
    local_shown=0
    for target in "${PRESERVED[@]}"; do
        ((local_shown++ >= 15)) && { printf '  … y %d más\n' "$((${#PRESERVED[@]} - 15))"; break; }
        printf '    - %s\n' "${target/#$HOME/~}"
    done
fi
((DRY_RUN)) && printf '  (dry-run: no se escribió nada)\n'
