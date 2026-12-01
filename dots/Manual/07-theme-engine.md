# 07 — theme-engine (plantillas de tema)

Motor de renderizado de configuración compartido por `aspire-bg` y los
consumidores de `aspire-core`. La sustitución de tokens y publicación de
archivos se hace en Rust; no ejecuta scripts shell para generar
configuración.

## Anatomía de un tema

Un tema es una carpeta en `~/.dots/assets/themes/<id>/` (o en
`~/.local/share/aspire/themes/<id>/` para temas creados por el usuario).
El `id` es el nombre de la carpeta y debe ser un slug.

```
<id>/
├── theme.toml        # metadatos: nombre, sistema, tinty_id, fuente, iconos, fondo
├── scheme.yaml       # paleta base16/base24 (opcional si existe tinty_id)
├── colors.toml       # paleta semántica + ANSI que usa aspire-core
├── wallpapers/       # fondos; el tema elige uno de aquí
├── include/          # opcional: archivos literales que sobrescriben el render
├── templates/        # opcional: plantillas .tpl propias del tema
├── fonts/            # opcional: fuentes incluidas
└── icons/            # opcional: pack de iconos incluido
```

Prioridad al resolver la paleta: `colors.toml` manda en los campos
semánticos y en los slots ANSI que defina; `scheme.yaml` (o el `tinty_id`)
aporta el resto. Si no hay `colors.toml`, se usa solo el esquema.

`theme.toml`:

```toml
name    = "Retro 82"
system  = "base24"          # base16 | base24
tinty_id = "retro-82"       # respaldo si falta scheme.yaml
wallpaper = "random"        # opcional: "random" o un nombre de wallpapers/
default_wallpaper = "18-last-signal.jpg"  # opcional: dentro de wallpapers/
# font  = { family = "...", source = "bundled|global|system" }
# icons = { name = "...", source = "bundled|global|system" }
```

El fondo siempre sale de `wallpapers/` dentro de la carpeta del tema:
`wallpaper` tiene prioridad; si falta, se usa `default_wallpaper`; si
tampoco existe, se elige uno al azar de esa carpeta.

`colors.toml`:

```toml
background     = "#00172e"
background_alt = "#001123"
foreground     = "#f6dcac"
selected       = "#faa968"
selectedtext   = "#00172e"
active         = "#faa968"
urgent         = "#f85525"
focus          = "#faa968"   # opcional; si falta, usa selected

[ansi]
color0  = "#00172e"
# ... color1..color15
```

## Flujo

1. `aspire-bg` obtiene la paleta desde Matugen o desde el esquema Tinty
   activo.
2. `aspire-core` lee `~/.config/theme-engine/templates/<app>.tpl`.
3. Sustituye tokens y rechaza los desconocidos, mal formados o ausentes.
4. Escribe todos los resultados en un staging temporal, valida nombres,
   archivos y ausencia de tokens pendientes.
5. Renombra staging a un directorio publicado y crea un symlink temporal.
   `std::fs::rename` reemplaza `~/.config/theme-engine/current`
   atómicamente.
6. El directorio renderizado anterior se elimina al confirmar el cambio.
   Durante la aplicación se conserva un journal que permite volver al
   render anterior si algo falla (ver **Atomicidad**).

El staging, el directorio publicado y el symlink están bajo
`~/.config/theme-engine`, en el mismo filesystem. Si `current` existe
como directorio real (no symlink), la operación falla sin reemplazarlo.
Si aún no existe `templates/`, el motor conserva el flujo de paleta
canónica previo y no cambia `current`.

## Tokens

Los colores se insertan como `#RRGGBB`:

| Token | Valor |
|---|---|
| `${bg}` | Alias de `${background}` |
| `${fg}` | Alias de `${foreground}` |
| `${background}` | Fondo |
| `${background_alt}` | Fondo alternativo |
| `${foreground}` | Texto principal |
| `${selected}` | Color de selección |
| `${selectedtext}` | Texto de selección |
| `${active}` | Color activo |
| `${urgent}` | Color urgente |
| `${color0}`…`${color15}` | Slots ANSI |

Tinty proporciona los 16 slots leyendo los datos del esquema sin
ejecutarlo. Matugen los deriva de roles de su paleta Material y usa roles
canónicos como fallback.

Ejemplo `~/.config/theme-engine/templates/foot.ini.tpl`:

```ini
background=${color0}
foreground=${color15}
selection-background=${selected}
selection-foreground=${selectedtext}
```

El nombre de salida será `foot.ini` dentro de
`~/.config/theme-engine/current/`. Las plantillas son archivos planos,
sin subdirectorios ni ejecución de comandos.

## Recarga de aplicaciones y datos de esquemas

Después de aplicar la paleta, `aspire-core` conserva las señales y
comandos de recarga existentes para Mango, Mako, terminales y Waybar.
Waybar se declara explícitamente en `~/.config/theme-engine/targets.toml`:

```toml
[waybar]
signal = "SIGUSR2"
process = "waybar"
```

Así recarga `config.jsonc` y `style.css` al final de `apply_system()` y toma
los `@define-color` nuevos de `current/colors.css`. Sin esa entrada, GTK
puede conservar en caché la paleta anterior y la barra queda con los colores
del tema anterior hasta reiniciarla a mano.

`wob` tampoco recarga su configuración en caliente. `targets.toml` lo
reinicia con `~/.config/mango/scripts/wob-restart.sh`, que conserva el
pipeline `tail -f /tmp/wobpipe | wob`; así la barra de volumen/brillo
estrena el `bar_color` (el acento del tema) al cambiar de tema. El script
solo actúa si `wob` estaba corriendo.

Las plantillas de terminales/rofi de `~/.config/tinty/config.toml` están
desactivadas: `aspire-core` es el único que escribe `foot/colors-dark.ini`,
`rio.toml` y `rofi/colors/matugen-wallpaper.rasi` desde la paleta aplicada,
así que el color de fuentes y selección coincide con el tema Tinty activo. El
destino `[rio]` de `targets.toml` toca también `themes/aspire.toml` y
`themes/matugen.toml` para que Rio recargue el tema, no solo `config.toml`.

El tema `simple-bar` usa el acento del tema con `alpha(@accent, 0.85)` en
texto e iconos (más suave, sin dejar de ser el color del sistema). Se corrigió
un `@define-color urgent @urgent;` autorreferencial que impedía resolver la
paleta al recargar.

Los consumidores que leen `colors.rasi` buscan primero
`current/colors.rasi` y luego el archivo canónico anterior en la raíz.

Los esquemas Tinty y personalizados siguen siendo entradas en
`~/.local/share/tinted-theming/tinty/`; no se copian al directorio
`current/`. Los scripts estándar y los YAML custom se parsean como datos
y no se ejecutan para renderizar configuración. El tema activo se
reemplaza, no se versiona.

## Aplicaciones que heredan el tema

### Neovim / LazyVim

`~/.config/theme-engine/templates/nvim-palette.lua.tpl` genera
`current/nvim-palette.lua` con la paleta activa. El módulo
`~/.config/nvim/lua/aspire/theme.lua` la lee y construye los grupos de
resaltado: editor, sintaxis clásica, treesitter, LSP, diagnósticos y los
plugins de LazyVim (blink.cmp, snacks, telescope, neo-tree, which-key,
noice, gitsigns, bufferline, lazy, mason, trouble, todo-comments, flash,
fidget, navic, mini.icons…).

- Se aplica en `VimEnter` y en `VeryLazy`.
- `lua/plugins/theme.lua` desactiva el colorscheme por defecto de LazyVim
  con `colorscheme = function() end` y fija lualine a `theme = "aspire"`.
- `lua/lualine/themes/aspire.lua` deriva la barra de estado de la paleta.
- Un watcher (`vim.uv.new_fs_event`) vigila `~/.config/theme-engine`: al
  cambiar de tema con `aspire-bg` o `aspire-themes`, Neovim reaplica los
  colores sin reiniciar.
- Un tema puede pedir un colorscheme nativo con
  `assets/themes/<id>/include/nvim-colorscheme.lua`
  (`return { colorscheme = "dracula" }`). Si el plugin no está instalado,
  se ignora y se usa la paleta generada.

Comprobar:

```bash
nvim --headless -c 'lua vim.defer_fn(function()
  print(vim.inspect(vim.api.nvim_get_hl(0, { name = "Normal" })))
  vim.cmd("qa!")
end, 3000)'
```

`Normal.bg` debe ser el fondo del tema y `Normal.fg` el texto. Para volver
a un colorscheme propio: `:colorscheme gruvbox-material` (sigue instalado).

### Cava

`cava-theme.tpl` genera `current/cava-theme` a partir de los tokens.
`~/.config/cava/config` usa `theme = 'aspire'` y
`~/.config/cava/themes/aspire` es un symlink a `current/cava-theme`.
Cava no recibe señales: pulsa `r` (recargar) o `c` (solo colores) en la
ventana, o reinícialo.

### Apps que ya siguen el terminal

No necesitan plantilla propia porque leen los 16 colores ANSI del
terminal, que aspire-core reescribe en Kitty y foot:

- `btop` con `color_theme = "TTY"`.
- `yazi`, `htop`, `micro` (temas basados en terminal) y `fastfetch`.

### Añadir una app nueva

1. Crea `~/.config/theme-engine/templates/<app>.<ext>.tpl` usando los
   tokens de la tabla de arriba. El nombre de salida es el del archivo sin
   `.tpl` (por eso `nvim-palette.lua.tpl` genera `nvim-palette.lua`).
2. Enlaza la configuración de la app a
   `~/.config/theme-engine/current/<archivo>`.
3. Si la app necesita recarga, añade una entrada en
   `~/.config/theme-engine/targets.toml`:

```toml
[miapp]
signal = "SIGUSR1"
process = "miapp"
# o bien:
# command = "miapp --reload"
```

Un tema puede sobrescribir un archivo concreto con
`assets/themes/<id>/include/<archivo>` (copia literal, sin tokens). Por
ejemplo, `dracula/include/cava-theme` fuerza su gradiente y
`dracula/include/nvim-colorscheme.lua` selecciona el colorscheme nativo.

## Atomicidad al aplicar un tema

`themes::apply_package` funciona en tres fases:

1. **Preflight**: resuelve el esquema, construye la paleta (valida
   `colors.toml`), elige el fondo y comprueba que las fuentes/iconos
   incluidos existan. Si algo falla, no se ha tocado ningún archivo.
2. **Snapshot**: guarda en memoria el contenido de los archivos pequeños
   que se van a reescribir (`theme-engine/*`, `kitty/theme.conf`,
   `mako`, `walker`, `mango`, GTK, estado, enlaces de fuente/iconos y los
   valores de `gsettings`). Son unos pocos KB, así que el coste es
   despreciable. **No se crean copias en disco**: el snapshot vive solo en
   memoria y el render anterior se elimina al confirmar.
3. **Aplicación**: escribe paleta, renderiza plantillas (con un journal
   que permite volver al render anterior), terminales, fuente, iconos y
   fondo. Si cualquier paso devuelve error, se restaura el snapshot, se
   recarga todo con el tema anterior y se devuelve el error original.

La recarga de programas (`reload_all`) se hace una sola vez al final, no
entre pasos intermedios. El render de plantillas ya era atómico por sí
mismo (staging + intercambio de `current`); ahora además se puede
deshacer. En la práctica la aplicación sigue tardando lo mismo: el
snapshot añade un par de lecturas pequeñas y dos `gsettings get`.

Todos los flujos de color aplican con la misma transacción:

- `themes::apply_package` (tema con paquete): fases preflight, snapshot,
  aplicación, rollback.
- `theme_engine::apply_tinty_scheme` (esquema tinty suelto, p. ej.
  `base16-aspire-dracula`): igual, vía `apply_palette_transaction`.
- `theme_engine::apply_matugen` (wallpaper → matugen): mismo snapshot y
  transacción, que además cubre las plantillas de matugen (kitty, foot,
  rofi, ghostty) que matugen escribe por sí solo antes de devolver la
  paleta.

## Código y pruebas

- `../aspire/core/src/theme_engine.rs`: tokenización, renderizado,
  staging, validación y cambio atómico.
- `../aspire/core/src/transaction.rs`: snapshot y rollback de la
  aplicación de un paquete de tema.
- `../aspire/core/src/colors.rs`: lector semántico y slots ANSI.
- Validación: `cargo test --manifest-path .dots/aspire/core/Cargo.toml`.
