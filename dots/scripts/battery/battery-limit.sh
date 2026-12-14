#!/usr/bin/env bash
# Muestra y cambia el límite real de carga; no guarda un estado paralelo.
set -u

control=
state=
on_value=
off_value=

find_control() {
    local path value
    for path in \
        /sys/bus/wmi/drivers/acer-wmi-battery/health_mode \
        /sys/module/acer_battery_wmi/drivers/platform:acer_battery_wmi/acer_battery_wmi/acer_battery/health_mode
    do
        if [[ -r "$path" ]] && read -r value <"$path" && [[ "$value" == 0 || "$value" == 1 ]]; then
            control=$path state=$value on_value=1 off_value=0
            return
        fi
    done
    for path in /sys/class/power_supply/BAT*/charge_control_end_threshold; do
        if [[ -r "$path" ]] && read -r value <"$path" && [[ "$value" =~ ^([1-9][0-9]?|100)$ ]]; then
            control=$path state=$value on_value=80 off_value=100
            return
        fi
    done
    return 1
}

unavailable() {
    local guid=(/sys/bus/wmi/devices/79772EC5-04B1-4BFD-843C-61E7F77B6CC9-*)
    if [[ -e "${guid[0]}" && ! -d /sys/bus/wmi/drivers/acer-wmi-battery &&
        ! -d /sys/module/acer_battery_wmi ]]; then
        printf '%s\n' 'Límite no disponible: el WMI de Acer está presente, pero falta cargar acer-wmi-battery.'
    else
        printf '%s\n' 'Límite no disponible: Linux no expone un control de carga válido para esta batería.'
    fi
}

describe_state() {
    if [[ "$state" == "$on_value" ]]; then
        printf '%s\n' 'Límite activo: 80 %'
    elif [[ "$state" == "$off_value" ]]; then
        printf '%s\n' 'Límite desactivado: 100 %'
    else
        printf 'Límite actual: %s %%\n' "$state"
    fi
}

set_limit() {
    local value=$1 current
    [[ "$state" != "$value" ]] || return 0
    if [[ -w "$control" ]]; then
        printf '%s\n' "$value" >"$control" || return 1
    elif [[ "${2:-}" == terminal && -t 0 ]]; then
        # sudo puede pedir la contraseña en el terminal; tee recibe el valor por stdin.
        printf '%s\n' "$value" | sudo /usr/bin/tee "$control" >/dev/null || return 1
    else
        printf '%s\n' "$value" | pkexec /usr/bin/tee "$control" >/dev/null || return 1
    fi
    read -r current <"$control" && [[ "$current" == "$value" ]] || return 1
    state=$current
}

case "${1:-status}" in
    status|enable|disable|is-enabled|is-disabled)
        if ! find_control; then
            unavailable >&2
            exit 1
        fi
        case "$1" in
            is-enabled)  [[ "$state" == "$on_value" ]]; exit ;;
            is-disabled) [[ "$state" == "$off_value" ]]; exit ;;
        esac
        value=$state
        case "$1" in
            enable) value=$on_value ;;
            disable) value=$off_value ;;
        esac
        if set_limit "$value" terminal; then
            describe_state
            command -v notify-send >/dev/null &&
                notify-send 'Carga de batería' "$(describe_state)"
        else
            printf '%s\n' 'No se confirmó el cambio del límite de carga.' >&2
            command -v notify-send >/dev/null &&
                notify-send 'Carga de batería' 'No se confirmó el cambio.'
            exit 1
        fi
        ;;
    *) printf 'Uso: %s [status|enable|disable|is-enabled|is-disabled]\n' "$0" >&2; exit 2 ;;
esac
