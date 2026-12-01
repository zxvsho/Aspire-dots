# Applets de Rofi en los dotfiles

Cada applet tiene su carpeta con el script, el `.rasi` y un README que explica
qué editar.

| Carpeta | Uso | Atajo / acceso |
|---|---|---|
| `power/` | Perfiles de energía (power-saver / balanced / performance) y consumo en W | `SUPER+p` y clic en `battery#bat1` |

Archivos:

- `power-profiles.sh` — lógica: perfiles, consumo y acciones.
- `style-1.rasi` — tema (colores del theme-engine, fuente activa, esquinas cuadradas, 320×260).
- `README.md` — índice rápido de edición.

No hay applet de batería: fue sustituido por este menú.
