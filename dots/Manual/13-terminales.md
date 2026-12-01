# 13 — Terminales

Kitty es el terminal principal (Wayland, `single-instance`) y foot es el
terminal secundario. Ninguna aplicación usa un tercer terminal oficial.

---

## Kitty — terminal principal

| Prop | Valor |
|---|---|
| Config | `~/.config/kitty/kitty.conf` (+ `~/.config/kitty/theme.conf` generado) |
| Shell | `shell zsh` |
| Fuente | `JetBrainsMonoNL Nerd Font`, `font_size 11.0` |
| Tema | Generado por `aspire-core` (tinty/matugen); `include ~/.config/kitty/theme.conf` |
| Opacidad | `background_opacity 0.98`, `background_blur 1` |
| Borde enfocado | `active_border_color #c9a0ff` (sin borde azul focus-ring) |
| Layouts internos | `enabled_layouts splits,stack` |
| Control remoto | `allow_remote_control yes`, `listen_on unix:@mykitty` |

### Cómo se lanza (dónde se usa)

- `SUPER+Return` → `spawn,kitty --single-instance` (terminal principal diario)
- Waybar TUI módulos → `kitty --class aspire-* --single-instance`
- `close-tui.sh` actualizado para cerrar solo esas ventanas flotantes
- Nunca se lanza `foot` como principal ni se documenta un tercer terminal

### Copiar / pegar / seleccionar

| Tecla | Acción |
|---|---|
| `Ctrl+C` | `copy_to_clipboard` + notificación "Portapapeles: Texto copiado" |
| `Ctrl+Shift+C` | `send_text all \x03` (interrumpir comando en curso) |
| `Ctrl+V` | `paste_from_clipboard` |
| `Shift+↑ / ↓ / ← / →` | `select_line` (solo línea completa; Kitty no tiene `select_char`) |

`copy_on_select yes` está activo, así que seleccionar con el ratón copia
automáticamente al portapapeles.

### Divisiones y navegación

| Tecla | Acción |
|---|---|
| `Alt+N` | `launch --location=vsplit --cwd=current` |
| `Alt+M` | `launch --location=hsplit --cwd=current` |
| `Super+H` / `Super+L` / `Super+K` / `Super+J` | `neighboring_window` left/right/up/down |

### Search

| Tecla | Acción |
|---|---|
| `Ctrl+F` | `kitty +kitten search.py @active-kitty-window-id` (nueva división) |

### Zoom

| Tecla | Acción |
|---|---|
| `Ctrl++` / `Ctrl+=` | `change_font_size all +1` |
| `Ctrl+-` / `Ctrl+_` | `change_font_size all -1` |
| `Ctrl+0` | `change_font_size all 0` |

### Comandos útiles

```
kitty --list-actions     # lista todas las acciones soportadas
kitty +list-fonts        # lista fuentes disponibles
kitty +kitten search.py  # kitten de búsqueda de texto
```

---

## Foot — terminal secundario

| Prop | Valor |
|---|---|
| Config | `~/.config/foot/foot.ini` + `foot-opacity.ini` + `colors-dark.ini` |
| Shell | `/usr/bin/zsh` |
| Fuente | `JetBrainsMonoNL Nerd Font:size=10.5 pad=10x10` |
| Cursor | beam, blink sí, trail 1 |
| Transparencia | `alpha=0.9` (en `foot-opacity.ini`) |
| Portapapeles | `clipboard-copy=Control+c`, `clipboard-paste=Control+v` |

### Cómo se lanza (dónde se usa)

- `ALT+Return` → `spawn,foot` (terminal secundario rápido)
- No se documenta como terminal oficial para TUI ni scripts de menú

### Funciones principales

- Copiar/pegar con `Control+C` / `Control+V`.
- Seleccionar texto con el ratón; la selección por teclado (`Shift+flechas`) solo
  funciona dentro del **modo búsqueda** (`Ctrl+Shift+R`), no fuera de él.
- Tema de colores leído de `~/.config/foot/colors-dark.ini`, generado por
  `aspire-core` junto al de Kitty.

---

## MangoWM — cambiar el diseño de ventanas (rotar layouts)

Mango organiza las ventanas con un layout activo. Cada pulsación del atajo avanza
al siguiente diseño de una lista circular y vuelve al primero al final.

### Atajo principal

| Tecla | Acción |
|---|---|
| `SUPER+n` | `switch_layout` → siguiente layout en `circle_layout` |

### Orden actual de `circle_layout` (`~/.config/mango/config.toml`)

```
tile, scroller, grid, monocle, deck, center_tile, right_tile,
vertical_scroller, vertical_tile, vertical_grid, vertical_deck,
dwindle, fair, vertical_fair
```

Son los 14 layouts soportados por MangoWM. Para cambiar el orden o excluir
uno, edita esa lista y recarga Mango con `SUPER+CTRL+Return`.

### Atajos directos de layout

| Tecla | Acción |
|---|---|
| `CTRL+SUPER+i` | `setlayout,tile` |
| `CTRL+SUPER+l` | `setlayout,scroller` |
| `CTRL+SUPER+t` | `incnmaster,1` (añade una ventana al área principal) |
| `CTRL+SUPER+Shift+T` | `incnmaster,-1` (quita una ventana del área principal) |

### Organización de ventanas (foco, mover, redimensionar)

| Tecla | Acción |
|---|---|
| `ALT+← / → / ↑ / ↓` | `focusdir` (mover foco) |
| `SUPER+Shift+← / → / ↑ / ↓` | `exchange_client` (intercambiar ventana) |
| `SUPER+Tab` | `focusstack,next` |
| `SUPER+u` | `focuslast` |
| `CTRL+Shift+← / → / ↑ / ↓` | `movewin` (±50 px) |
| `CTRL+ALT+← / → / ↑ / ↓` | `resizewin` (±50 px) |
| `ALT+SHIFT+X` / `ALT+SHIFT+Z` | `incgaps` (+1 / -1) |
| `ALT+SHIFT+R` | `togglegaps` |
| `ALT+o` | `toggleoverview,0` |
| `ALT+w` | `togglefloating` |
| `ALT+f` / `ALT+SHIFT+f` | `togglefullscreen` |
| `ALT+z` | `toggle_scratchpad` |
| `ALT+e` | `set_proportion,1.0` |
| `ALT+x` | `switch_proportion_preset` |
| `SUPER+i` | `minimized` |
| `SUPER+Shift+I` | `restore_minimized` |
| `SUPER+o` | `toggleoverlay` |
| `SUPER+g` | `toggleglobal` |

### Cambio de tags y monitores

| Tecla | Acción |
|---|---|
| `Ctrl+1..9` | `view,1..9,0` (ver tag) |
| `ALT+1..9` | `tag,1..9` (enviar ventana al tag) |
| `Ctrl+Super+1..9` | `toggletag,1..9` |
| `SUPER+← / → / ↑ / ↓` | `focusmon` (cambiar foco de monitor) |
| `SUPER+ALT+← / → / ↑ / ↓` | `tagmon` (enviar ventana a otro monitor) |

### Recargar configuración

| Tecla | Acción |
|---|---|
| `SUPER+CTRL+Return` | `reload_config` (recarga Mango sin reiniciar) |

Más detalle en **[02 — Estructura general](./02-estructura-general.md)**,
sección "Cambiar el diseño de las ventanas".

---

## Referencias

- `man kitty`, `man foot`, `man foot.ini`, `man mango`
- `mango -p` (valida TOML de Mango)
- `~/.config/mango/bind.toml` (binds activos; `bind.conf` es legacy)
- `~/.config/kitty/kitty.conf` + `~/.config/kitty/theme.conf`
- `~/.config/foot/foot.ini` + `~/.config/foot/foot-opacity.ini`
