# 12 — aspire-themes (selector de temas)

Selector de temas completo (paleta + fondo + fuente + iconos) para MangoWM.
Implementado en Rust con Smithay Client Toolkit (SCTK), `tiny-skia` y
`cosmic-text`, sobre Wayland layer-shell. El diseño de consola retro toma sus
colores de la paleta activa y se actualiza al cambiar el tema del escritorio.

## Atajos

| Tecla | Efecto |
|---|---|
| `↑` / `↓` | Mueven la selección y actualizan la vista previa |
| `N` | Muestra otro fondo del tema, si tiene varios |
| `Enter` | Aplica el tema seleccionado y cierra |
| `Esc` | Cierra sin aplicar |

Las flechas funcionan aunque el puntero no esté sobre la ventana. Al llegar al
final, la selección no da la vuelta. Moverla actualiza solo la tarjeta de vista
previa; la ventana mantiene los colores del tema activo. También puedes elegir
un tema con el ratón y aplicar exactamente el fondo que estás viendo.

## Bind

`SUPER+t` → `pkill -x aspire-themes || ~/.local/bin/aspire-themes` (toggle).

## Arranque

`timeout 3 ~/.local/bin/aspire-themes` debe terminar con código 124.
