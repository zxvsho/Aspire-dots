#!/bin/bash
# Reinicia wob para que relea ~/.config/wob/wob.ini.
# wob no recarga su configuración en caliente, así que al cambiar de tema hay
# que reiniciarlo manteniendo el pipeline tail -f /tmp/wobpipe | wob.
set +e

# Solo actuamos si wob estaba corriendo (no lo arrancamos si el usuario lo cerró).
pgrep -x wob >/dev/null 2>&1 || exit 0

pkill -x wob 2>/dev/null
# Cierra el tail asociado al FIFO. El patrón está en la línea de comandos de
# tail, no en la de este script.
pkill -f "tail -f /tmp/wobpipe" 2>/dev/null

# Da un instante al compositor para liberar la superficie.
for _ in 1 2 3 4 5; do
    pgrep -x wob >/dev/null 2>&1 || break
    sleep 0.05
done

if [[ -p /tmp/wobpipe ]]; then
    setsid sh -c 'tail -f /tmp/wobpipe | wob -c "$HOME/.config/wob/wob.ini"' \
        >/dev/null 2>&1 &
fi
