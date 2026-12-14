#!/usr/bin/env bash
# Bloquea la cámara por software o la vuelve a habilitar.
# Desvincula las interfaces UVC y deja una lista negra del módulo: ninguna
# aplicación puede abrir la cámara, aunque ya la tuviera abierta, y el bloqueo
# se conserva tras reiniciar.
set -u

module=uvcvideo
blacklist=/etc/modprobe.d/aspire-camera.conf

blocked() {
    [[ -e "$blacklist" ]]
}

camera_devices() {
    compgen -G '/dev/video*' >/dev/null
}

describe() {
    if blocked; then
        printf '%s\n' 'Cámara bloqueada'
    elif camera_devices; then
        printf '%s\n' 'Cámara disponible'
    else
        printf '%s\n' 'Cámara no conectada'
    fi
}

notify() {
    command -v notify-send >/dev/null && notify-send 'Cámara' "$1" 2>/dev/null
    return 0
}

# Las interfaces de vídeo USB siguen en sysfs aunque uvcvideo las suelte, así
# que se pueden volver a enlazar al desbloquear.
apply() {
    local action=$1
    if [[ "$action" == block ]]; then
        # Una sola autorización para escribir la lista negra y desvincular.
        pkexec /usr/bin/bash -c '
            printf "%s\n" "blacklist uvcvideo" > /etc/modprobe.d/aspire-camera.conf || exit 1
            for entry in /sys/bus/usb/devices/*:*/bInterfaceClass; do
                [[ -r "$entry" && $(cat "$entry") == 0e ]] || continue
                iface=${entry%/bInterfaceClass}; iface=${iface##*/}
                [[ -e /sys/bus/usb/drivers/uvcvideo/$iface ]] &&
                    printf "%s\n" "$iface" > /sys/bus/usb/drivers/uvcvideo/unbind 2>/dev/null
            done
            /usr/bin/modprobe -r uvcvideo 2>/dev/null
            exit 0
        ' || return 1
    else
        pkexec /usr/bin/bash -c '
            rm -f /etc/modprobe.d/aspire-camera.conf
            /usr/bin/modprobe uvcvideo 2>/dev/null
            for entry in /sys/bus/usb/devices/*:*/bInterfaceClass; do
                [[ -r "$entry" && $(cat "$entry") == 0e ]] || continue
                iface=${entry%/bInterfaceClass}; iface=${iface##*/}
                [[ -d /sys/bus/usb/drivers/uvcvideo ]] || break
                [[ -e /sys/bus/usb/drivers/uvcvideo/$iface ]] ||
                    printf "%s\n" "$iface" > /sys/bus/usb/drivers/uvcvideo/bind 2>/dev/null
            done
            exit 0
        ' || return 1
    fi
}

case "${1:-status}" in
    status)
        describe
        blocked && exit 1
        exit 0
        ;;
    is-blocked)
        blocked
        exit
        ;;
    is-available)
        blocked && exit 1
        exit 0
        ;;
    block|unblock)
        apply "$1" || { printf '%s\n' 'No se confirmó el cambio.' >&2; exit 1; }
        describe
        notify "$(describe)"
        ;;
    toggle)
        if blocked; then apply unblock; else apply block; fi || exit 1
        describe
        ;;
    *)
        printf 'Uso: %s [status|block|unblock|toggle|is-blocked|is-available]\n' "$0" >&2
        exit 2
        ;;
esac
