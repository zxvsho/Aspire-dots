#!/usr/bin/env bash
# Bloquea la cámara descargando su controlador UVC o la vuelve a habilitar.
# El bloqueo es por software: mientras uvcvideo no esté cargado, ninguna
# aplicación puede abrir /dev/video*. La lista negra lo mantiene tras reiniciar.
set -u

module=uvcvideo
blacklist=/etc/modprobe.d/aspire-camera.conf
config_dir=${XDG_CONFIG_HOME:-$HOME/.config}
rofi_theme="$config_dir/rofi/extra/camera-block/style.rasi"

loaded() {
    grep -q "^${module} " /proc/modules
}

camera_devices() {
    compgen -G '/dev/video*' >/dev/null
}

describe() {
    if loaded; then
        if camera_devices; then
            printf '%s\n' 'Cámara disponible'
        else
            printf '%s\n' 'Controlador cargado, sin cámara conectada'
        fi
    else
        printf '%s\n' 'Cámara bloqueada'
    fi
}

notify() {
    command -v notify-send >/dev/null && notify-send 'Cámara' "$1" 2>/dev/null
    return 0
}

apply() {
    local action=$1
    if [[ "$action" == block ]]; then
        # Una sola autorización: deja la lista negra y descarga el módulo.
        pkexec /usr/bin/bash -c '
            printf "%s\n" "blacklist uvcvideo" > /etc/modprobe.d/aspire-camera.conf &&
            /usr/bin/modprobe -r uvcvideo
        ' || return 1
    else
        pkexec /usr/bin/bash -c '
            rm -f /etc/modprobe.d/aspire-camera.conf
            /usr/bin/modprobe uvcvideo
        ' || return 1
    fi
}

case "${1:-menu}" in
    menu)
        if loaded && camera_devices; then
            row=0
        elif loaded; then
            row=0
        else
            row=1
        fi
        choice=$(printf '%s\n' 'Bloquear cámara' 'Desbloquear cámara' |
            rofi -theme "$rofi_theme" -dmenu -p 'Cámara' -mesg "$(describe)" \
                -format i -no-custom -selected-row "$row") || exit 0
        case "$choice" in
            0) action=block ;;
            1) action=unblock ;;
            *) exit 0 ;;
        esac
        if apply "$action"; then
            notify "$(describe)"
            exit 0
        fi
        rofi -theme "$rofi_theme" -e 'No se confirmó el cambio. Revisa la autorización.'
        exit 1
        ;;
    status)
        describe
        loaded && exit 0
        exit 1
        ;;
    block|unblock)
        apply "$1" || { printf '%s\n' 'No se confirmó el cambio.' >&2; exit 1; }
        describe
        ;;
    toggle)
        if loaded; then apply block; else apply unblock; fi || exit 1
        describe
        ;;
    *)
        printf 'Uso: %s [menu|status|block|unblock|toggle]\n' "$0" >&2
        exit 2
        ;;
esac
