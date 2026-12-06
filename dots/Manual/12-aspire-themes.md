# 12 — aspire-themes (selector de temas)

Selector de temas completo (paleta + fondo + fuente + iconos) para MangoWM.
Implementado en Rust con Relm4 0.11 sobre GTK4 y layer-shell.

## Atajos

| Tecla | Efecto |
|---|---|
| `↑` / `↓` | Mueven la selección y actualizan la vista previa |
| `Enter` | Aplica el tema seleccionado y cierra |
| `Esc` | Cierra sin aplicar |

Las flechas funcionan aunque el puntero no esté sobre la ventana. Al llegar al
final, la selección no da la vuelta. Moverla actualiza solo la tarjeta de vista
previa; la ventana mantiene los colores del tema activo.

## Bind

`SUPER+t` → `pkill -x aspire-themes || ~/.local/bin/aspire-themes` (toggle).

## Arranque

`timeout 3 ~/.local/bin/aspire-themes` debe terminar con código 124.