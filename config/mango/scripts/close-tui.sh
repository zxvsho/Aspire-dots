#!/bin/bash
# ESC cierra las TUIs flotantes de Rio lanzadas desde los módulos de Waybar.
# Solo actúa si la ventana enfocada es una de ellas; el resto de apps no se ven afectadas.

APPID="$(mmsg get focusing-client 2>/dev/null | python3 -c '
import json, sys
try:
    print(json.load(sys.stdin).get("appid", ""))
except Exception:
    pass
')"

case "$APPID" in
    aspire-peaclock|aspire-bluetui|aspire-impala|aspire-wiremix| \
    aspire-btop|aspire-battery)
        mmsg dispatch smartkillclient >/dev/null 2>&1
        ;;
esac
