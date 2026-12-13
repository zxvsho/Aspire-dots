# Menú de perfiles de energía (Rofi)

Selector de los tres perfiles de `powerprofilesctl` con estilo de
**applets/type-1/style-1.rasi** de [`adi1090x/rofi`](https://github.com/adi1090x/rofi),
adaptado a los dotfiles: colores del theme-engine, fuente activa de
`~/.config/rofi/fonts/font.rasi` y esquinas cuadradas.

## Opciones

```
  󰌪  power-saver
•  󰑲  balanced
   󰑣  performance
```

El prompt muestra el icono de **nivel de batería** (`󰁺`…`󰂂`) y cambia a
`󰂄` cuando está cargando o `󰂅` cuando está llena; la etiqueta es `PROFILE`.
El perfil activo no lleva ningún carácter añadido: Rofi lo resalta con `-a` y
el cursor arranca en esa fila (`-selected-row`). Donde antes estaba el texto del perfil
activo se muestra ahora el **consumo en vatios y el nivel actual**
(`Consumo X W · BAT N%`). Se aplica con `powerprofilesctl set <perfil>` y
confirma con notificación de mako.

## Acceso

- Clic en el módulo `battery#bat1` de Waybar.
- Atajo **`SUPER+p`** en Mango.

Sustituyó al selector anterior de la TUI `aspire-battery` y al applet de
batería, que se eliminaron.

## Archivos

- `power-profiles.sh`: script del menú (rutas absolutas y fuente dinámica).
- `style-1.rasi`: tema Rofi adaptado (ancho 320 px; altura automática ajustada
  a las 3 filas, sin valor fijo).
- `README.md`: este índice.

Para editar: cambia las opciones y teclas en `power-profiles.sh`; cambia
colores, fuente o dimensiones en `style-1.rasi`.
