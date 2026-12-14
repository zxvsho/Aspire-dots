# 02 — Estructura general actual

Cómo se organizan el repositorio, la copia instalada y los archivos de
configuración. Verificado contra el sistema real (diciembre de 2026).

---

## Repositorio y sistema: dos árboles espejo

| En el repositorio | En el sistema | Contenido |
|---|---|---|
| `config/` | `~/.config/` | Configuración estática de cada aplicación. |
| `dots/` | `~/.dots/` | Lógica y recursos propios: crates Rust, scripts, assets y Manual. |
| `README.md`, `.zshrc`, `.bashrc`, `.bash_profile`, `.gitconfig` | `~/` | Archivos de shell y de Git. |
| `packages/` | — | Listas de paquetes (`arch.txt`, `aur.txt`) que usa el instalador. |
| `assets/` | — | Capturas para el README; no se instala. |

`install.sh` copia ambos árboles con `cp -a`:

```bash
config/  ──▶  ~/.config/
dots/    ──▶  ~/.dots/
```

El repositorio es la **fuente de verdad**. `~/.dots` y `~/.config` son la
copia de trabajo que usan los programas. Para conservar un cambio, edítalo en
`config/` o `dots/` y haz commit; editar solo `~/.config` sirve para probar,
pero se pierde en la siguiente instalación.

`install.sh` no borra archivos sobrantes de `~/.config`. Solo
`--prune-apps` limpia `~/.dots/aspire` y `~/.dots/bin` para sincronizar las
aplicaciones con el repositorio.

## Árbol del repositorio

```
Aspire-dots/
├── bootstrap.sh          # clona en /tmp y ejecuta install.sh
├── install.sh            # instalador (paquetes, configs, apps, greetd)
├── packages/             # arch.txt y aur.txt
├── assets/screenshots/   # capturas del README
├── config/               # espejo de ~/.config
└── dots/                 # espejo de ~/.dots
    ├── Manual/           # documentación (archivos NN-nombre.md)
    ├── aspire/
    │   ├── core/         # crate compartido: color, estado y plantillas
    │   ├── graph/        # crate gráfico compartido (tiny-skia, cosmic-text)
    │   ├── aspire-bg/    # selector de fondos y esquemas
    │   ├── aspire-clip/  # portapapeles
    │   ├── aspire-menu/  # menú global (actions/, lib/, src/, menu.toml)
    │   ├── aspire-themes/# selector de temas
    │   ├── aspire-tui/   # TUI de utilidades (también se instala como aspire-tools)
    │   └── loom/         # editor de paletas
    ├── assets/
    │   ├── themes/            # paquetes de tema (colors.toml, scheme.yaml,
    │   │                      # theme.toml y wallpapers/)
    │   ├── waybar-themes/     # temas de Waybar; hoy simple-bar
    │   ├── waybar-palettes/   # paletas de Waybar
    │   ├── waybar-templates/  # plantillas de Waybar
    │   ├── fonts/             # fuentes incluidas
    │   ├── rio-update-config/ # configuración auxiliar de Rio
    │   ├── logs/              # recursos de logotipos
    │   └── aspire-logo.txt
    ├── bin/               # staging de binarios; solo .gitkeep se versiona
    ├── build.sh           # compila los crates y actualiza ~/.local/bin
    ├── greetd/            # tema y activación del login Wayland
    └── scripts/
        ├── lib.sh         # helpers de install.sh y build.sh
        ├── acer-battery/  # instalador opcional del controlador Acer
        ├── battery/       # control del límite de carga
        ├── camera/        # bloqueo por software de la cámara
        └── rofi/
            ├── powermenu.sh
            ├── applets/   # applets heredados
            └── power-profiles/
                ├── power-profiles.sh
                ├── style-1.rasi
                └── README.md
```

`dots/bin/` está ignorado por Git salvo `.gitkeep`; los binarios se generan
con `build.sh` o se descargan como release. `dots/assets/custom-themes/` no
existe en el repositorio: es una carpeta local para temas propios.

## Árbol instalado de `~/.dots/`

La copia instalada reproduce el árbol anterior y añade lo generado:

```
~/.dots/
├── Manual/       # Manual instalado (mismo contenido que dots/Manual/)
├── aspire/       # crates y fuentes (incluye target/ si se compiló)
├── assets/       # temas, fuentes y recursos (puede incluir custom-themes/)
├── bin/          # binarios compilados; ~/.local/bin apunta aquí
├── build.sh
├── greetd/
└── scripts/
```

`~/.local/bin/<app>` es un enlace simbólico a `~/.dots/bin/<app>`. No hay
binarios versionados en el repositorio; se generan al instalar o al ejecutar
`build.sh`:

```bash
~/.dots/build.sh              # compila todas las apps y crea los symlinks
~/.dots/build.sh aspire-bg    # compila solo una app
~/.dots/build.sh --no-link    # compila sin tocar ~/.local/bin
~/.dots/build.sh --dry-run    # muestra lo que haría
```

## Configuración en `~/.config/`

Cada programa lee su carpeta. Las que mantiene este dotfile:

```
~/.config/
├── mango/          # sesión Mango
│   ├── config.toml # configuración general + source de los otros TOML
│   ├── env.toml
│   ├── bind.toml
│   ├── monitor.toml
│   ├── tag.toml
│   ├── rule.toml
│   ├── autostart.sh
│   └── scripts/    # volumen, micrófono, brillo, close-tui, WOB, etc.
├── rofi/           # temas .rasi, paletas y marcadores de estilo
├── rofi-menu/      # compatibilidad: menu.toml -> ~/.dots/aspire/aspire-menu/menu.toml
├── waybar/         # config.jsonc, style.css, colors.css y current
├── theme-engine/   # paleta generada, fuente y plantillas
├── color-engine/   # estado del motor de color (tema Tinty activo)
├── aspire-bg/      # config.ini y wallhaven/
├── mako/           # notificaciones
├── rio/ foot/ kitty/ alacritty/ ghostty/   # terminales
├── favnyr/ yazi/   # gestores de archivos
├── fish/ nvim/ micro/ btop/ fastfetch/ cava/ mpv/
├── gtk-3.0/ gtk-4.0/ fontconfig/ qt*/ Kvantum/
└── ...             # resto de aplicaciones (Thunar, navegadores, etc.)
```

No todas las carpetas de `~/.config/` pertenecen al dotfile. Las aplicaciones
que solo guardan su estado personal (por ejemplo `Code/`, `Electron/`,
`chromium/`, `go/` o `dconf/`) no se versionan o se ignoran en `.gitignore`.

### Mango

`~/.config/mango/config.toml` es el punto de entrada. Contiene los ajustes
generales (layouts, animaciones, bordes, gaps, teclado) y carga los cinco
TOML mediante `source`:

```toml
[global]
source = ["./env.toml", "./bind.toml", "./rule.toml", "./monitor.toml", "./tag.toml"]
```

- `env.toml`: variables de entorno de la sesión.
- `bind.toml`: atajos de teclado, ratón, rueda y gestos.
- `rule.toml`: reglas de ventanas y capas.
- `monitor.toml`: monitores y escalado.
- `tag.toml`: tags por monitor.

`autostart.sh` inicia los servicios de la sesión y `scripts/` guarda las
utilidades que llaman los atajos. Los antiguos `config.conf`, `bind.conf`,
`env.conf`, `monitor.conf` y `tag.conf` ya no existen: Mango trabaja solo con
TOML. Si quedaban en `~/.config/mango`, Mango los prefiere sobre los TOML; el
instalador los aparta a `~/.aspire-backup/mango-conf-*`.

`aspire-core` actualiza los colores de `config.toml` y deja copias de
seguridad `config.toml.bak-<marca>` antes de escribir. Están ignoradas por
Git y no son configuración activa.

Para validar y recargar:

```bash
mango -p                            # debe salir 0
mmsg dispatch reload_config         # recarga en vivo
```

### Rofi

`~/.config/rofi/` guarda solo temas y estado; la lógica está en
`~/.dots/scripts/rofi/`.

| Ruta | Contenido |
|---|---|
| `config.rasi` | Modos (`drun`, `run`, `filebrowser`, `window`) y opciones generales. |
| `fonts/font.rasi` | Fuente común de todos los temas; la actualiza Style → Font. |
| `font.rasi` | Enlace simbólico a `fonts/font.rasi` para configuraciones antiguas. |
| `launchers/style1.rasi` … `style16.rasi` | Dieciséis estilos del lanzador. |
| `launchers/selector/` | Tema de las listas `dmenu` de los selectores. |
| `launchers/retro-simple/` | Tema compacto del selector de Waybar. |
| `applets/style1.rasi` … `style15.rasi` | Quince estilos de applets. |
| `applets/shared/` | `colors.rasi`, `fonts.rasi` y `theme.bash` (estilo activo). |
| `powermenu/style1.rasi` … `style5.rasi` | Cinco estilos del powermenu. |
| `extra/battery-limit/` | Tema del selector del límite de carga. |
| `extra/clipboard/` | Tema del portapapeles; la acción vigente es `Utils/clipboard.sh`. |
| `extra/menu-design.rasi` | Diseño del antiguo menú jerárquico, como referencia. |
| `colors/` | Paletas generadas (por ejemplo, `matugen-wallpaper.rasi`). |
| `images/` | Imágenes de los temas. |
| `launcher_activo`, `powermenu_activo` | Marcadores de estilo (`style1`, `style3`). |

Los nombres son de una sola dimensión (`styleN.rasi`) para que el marcador
coincida con la ruta del tema. Los scripts aceptan también formatos antiguos
(`type1/style1`, `type-1/style-1`, `style-1`) y se quedan con el número.

### Waybar

`~/.config/waybar/` se regenera al aplicar un tema de Waybar:

| Archivo | Origen |
|---|---|
| `config.jsonc` | Enlace al `config.jsonc` del tema activo en `~/.dots/assets/waybar-themes/<slug>/`. |
| `style.css` | Archivo generado que importa la paleta y el CSS del tema activo. |
| `colors.css` | Enlace a `~/.config/theme-engine/current/colors.css`. |
| `current` | Slug del tema activo (`simple-bar`). |
| `.previous/` | Copia del tema anterior para revertir si Waybar no arranca. |

El selector vive en
`~/.dots/aspire/aspire-menu/actions/Style/MenuBar/selector.sh` y también se
abre con `SUPER+ALT+b`. Los temas disponibles están en
`~/.dots/assets/waybar-themes/` y `~/.dots/assets/custom-themes/`.

Los módulos de `simple-bar` usan el acento de la paleta. El texto se pinta
con una variante clara del acento (`mix(@selected, white, 0.3)`) para que no
se vea apagado sobre el fondo; hovers y resaltados siguen usando el acento
base.

### Motor de color: `theme-engine` y `color-engine`

| Ruta | Papel |
|---|---|
| `~/.config/color-engine/active` | Motor activo (`tinty`). |
| `~/.config/color-engine/tinty-theme` | Esquema activo (`base24-aspire-retro-82`). |
| `~/.config/color-engine/settings.toml` | Aplicaciones y plantillas que reciben la paleta. |
| `~/.config/color-engine/last-wallpaper` | Último fondo aplicado (ignorado por Git). |
| `~/.config/theme-engine/targets.toml` | Destinos y comandos de recarga (Mango, Mako, Waybar, terminales). |
| `~/.config/theme-engine/templates/` | Plantillas `*.tpl` de cada destino. |
| `~/.config/theme-engine/colors.{css,rasi}` | Paleta generada y archivos de respaldo versionados. |
| `~/.config/theme-engine/font.css` | Fuente global generada. |
| `~/.config/theme-engine/current` | Enlace al render activo (`.rendered-*`). |

`current/` contiene la salida ya renderizada (`colors.css`, `colors.rasi`,
`rio.toml`, `gtk.css`, `mako/`, `nvim-palette.lua`, `fuzzel.ini`,
`cava-theme`). Es un enlace atómico: el motor prepara un directorio
`.rendered-*`, valida todo y luego mueve el enlace. Por eso no se edita a
mano.

### Otras configuraciones propias

| Aplicación | Ruta | Notas |
|---|---|---|
| Aspire Menu | `~/.dots/aspire/aspire-menu/menu.toml` | Fuente única del menú. `~/.config/rofi-menu/menu.toml` es un enlace de compatibilidad. |
| Aspire BG | `~/.config/aspire-bg/config.ini` | Backend, carpeta, fondo, `fill`, orden y color. Caché en `~/.cache/aspire-bg/`. |
| Aspire Clip | — | Lee `cliphist`; no tiene configuración propia. |
| Loom | `~/.local/share/loom/themes/` | Paletas YAML guardadas; no usa `~/.config/loom/`. |
| greetd | `/etc/greetd/config.toml` | La fuente y el tema viven en `~/.dots/greetd/`. |
| Kitty | `~/.config/kitty/kitty.conf` + `theme.conf` generado | `theme.conf` lo escribe el motor de color. |
| Foot | `~/.config/foot/foot.ini` + `foot-opacity.ini` | Los colores están en `colors-dark.ini` / `colors-light.ini`, generados. |
| Rio | `~/.config/rio/config.toml` | Tema en `themes/aspire.toml`, enlazado al render activo. |
| Favnyr | `~/.config/favnyr/config.toml` | Gestor de archivos principal. |
| Yazi | `~/.config/yazi/` | Gestor de archivos de terminal. |
| Aspire Themes | — | Lee los paquetes de `~/.dots/assets/themes/`. |
| Aspire TUI | — | Se instala como `aspire-tui` y `aspire-tools`. |

## Archivos de estado y generados

| Archivo | Ejemplo | Quién lo escribe |
|---|---|---|
| `~/.config/color-engine/active` | `tinty` | `aspire-core` |
| `~/.config/color-engine/tinty-theme` | `base24-aspire-retro-82` | Aspire BG / Aspire Themes |
| `~/.config/color-engine/last-wallpaper` | ruta del fondo | `aspire-bg` |
| `~/.config/theme-engine/current/` | `colors.css`, `rio.toml`, … | `aspire-core::theme_engine` |
| `~/.config/rofi/launcher_activo` | `style1` | Style → Launcher |
| `~/.config/rofi/powermenu_activo` | `style3` | Style → Powermenu |
| `~/.config/rofi/applets/shared/theme.bash` | `style="$HOME/.config/rofi/applets/style1.rasi"` | Style → Applets |
| `~/.config/waybar/current` | `simple-bar` | Selector de Waybar |
| `~/.config/mango/config.toml.bak-*` | copia con marca de tiempo | `aspire-core` antes de escribir colores |

Estos archivos no se editan a mano ni se versionan (salvo los respaldos de
`theme-engine/colors.*` que sí están en el repositorio).

## Binds activos de Mango

La lista completa está en `~/.config/mango/bind.toml`. Los principales:

```
SUPER+space      →  Aspire Menu (toggle)
ALT+space        →  lanzador Rofi drun con launcher_activo
SUPER+Return     →  kitty
ALT+Return       →  foot
SUPER+e          →  favnyr
SUPER+w          →  aspire-bg (toggle)
SUPER+v          →  aspire-clip (toggle)
SUPER+t          →  aspire-themes (toggle)
SUPER+x          →  ~/.dots/scripts/rofi/powermenu.sh (powermenu heredado)
SUPER+p          →  ~/.dots/scripts/rofi/power-profiles/power-profiles.sh
SUPER+l          →  ~/.dots/aspire/aspire-menu/actions/System/lock.sh
SUPER+ALT+b      →  selector de tema de Waybar
SUPER+q / SUPER+b→  alterna Waybar (matar/lanzar)
SUPER+CTRL+Return→  mmsg dispatch reload_config
SUPER+m          →  quit (cierra la sesión de Mango)
ALT+q            →  cierra la ventana enfocada
ALT+Tab          →  carrusel Overcircle de ventanas
ALT+f            →  maximiza en el área de trabajo
ALT+SHIFT+f      →  pantalla completa
ALT+p            →  pantalla completa
ALT+o            →  overview
ALT+z            →  scratchpad
SUPER+n          →  siguiente layout de ventanas
CTRL+SUPER+i     →  layout tile
CTRL+SUPER+l     →  layout scroller
SUPER+SHIFT+s    →  captura de región (solo portapapeles)
Print            →  captura de pantalla completa (solo portapapeles)
SUPER+CTRL+s     →  captura de región (portapapeles + disco)
SUPER+CTRL+Print →  captura de pantalla completa (portapapeles + disco)
```

La lista de escritorio también incluye los movimientos de ventanas
(`SUPER+SHIFT+flechas`), el cambio de tags (`SUPER+1…9`, `CTRL+1…9`,
`ALT+1…9`), el foco (`ALT+flechas`) y el volumen, micrófono y brillo en las
teclas multimedia.

### Layouts

`SUPER+n` ejecuta `switch_layout` y recorre la lista `circle_layout` de
`~/.config/mango/config.toml`. Mango 0.19.14 admite estos 14 layouts:

`tile`, `scroller`, `grid`, `monocle`, `deck`, `center_tile`, `right_tile`,
`vertical_scroller`, `vertical_tile`, `vertical_grid`, `vertical_deck`,
`dwindle`, `fair` y `vertical_fair`.

Para cambiar el orden, edita esa lista y recarga con `SUPER+CTRL+Return`.
También hay binds directos para `tile` (`CTRL+SUPER+i`) y `scroller`
(`CTRL+SUPER+l`). La referencia de layouts está en la documentación de Mango.

## Scripts

La lógica de sesión y de menús se reparte así:

| Ruta | Contenido |
|---|---|
| `~/.config/mango/autostart.sh` | Arranque de servicios de la sesión. |
| `~/.config/mango/scripts/` | Utilidades llamadas por atajos (`volume.sh`, `mic.sh`, `brightness.sh`, `close-tui.sh`, `wob-restart.sh`, …). |
| `~/.dots/scripts/lib.sh` | Helpers compartidos de `install.sh` y `build.sh`. |
| `~/.dots/scripts/acer-battery/install.sh` | Instalación opcional del controlador de carga Acer. |
| `~/.dots/scripts/rofi/powermenu.sh` | Powermenu Rofi heredado (`SUPER+x`). |
| `~/.dots/scripts/rofi/applets/` | Applets heredados; sus temas están en `~/.config/rofi/applets/`. |
| `~/.dots/scripts/battery/battery-limit.sh` | Activa o desactiva el límite de carga desde Aspire Menu. |
| `~/.dots/scripts/camera/camera.sh` | Bloquea o desbloquea la cámara desde Aspire Menu. |
| `~/.dots/scripts/rofi/power-profiles/` | Menú de perfiles de energía con su propio `style-1.rasi`. |
| `~/.dots/aspire/aspire-menu/actions/` | Acciones Bash de Aspire Menu, agrupadas por categoría. |

Los scripts eliminados (`rofi/menu.sh`, `rofi-menu.rasi`,
`rofi_menu_selector.sh`, `foot-osc-reload.sh`, `Utils/status-bar-selector.sh`
y los selectores propios de portapapeles) ya no están en el repositorio. El
menú vigente es Aspire Menu y el portapapeles se abre desde
`Utils/clipboard.sh`.

## Convenciones

| Regla | Descripción |
|---|---|
| `aspire-menu/actions/<Categoria>/` | Acciones del menú en PascalCase (`Style`, `Utils`, `System`). |
| `aspire-menu/lib/` | Código compartido; no se invoca directo desde el menú. |
| `~/.config/` | Configuración estática. La lógica propia vive en `~/.dots/`; la excepción son `mango/autostart.sh` y `mango/scripts/`, que Mango necesita junto a su configuración. |
| `themes/` | Paquetes de tema autocontenidos (`colors.toml`, `scheme.yaml`, `theme.toml`, `wallpapers/`). |
| `local/` | Por máquina y secretos; no se versiona. |
| Scripts de acción | `set -euo pipefail`, `SCRIPT_DIR` con defecto a `~/.dots/aspire/aspire-menu`, `exit 0`. |

## Flujo de color

```
Aspire BG / Aspire Themes eligen un paquete o un esquema Tinty
        │
        ▼
~/.config/color-engine/tinty-theme  (esquema activo)
        │
        ▼
aspire-core::theme_engine  →  paleta de 7 roles + 16/24 colores ANSI
        │
        ├── ~/.config/theme-engine/current/colors.{css,rasi}
        ├── ~/.config/mango/config.toml (focus/urgent)  →  mmsg reload_config
        ├── ~/.config/waybar/colors.css                →  SIGUSR2 a Waybar
        ├── Mako                                          →  makoctl reload
        └── plantillas de kitty, foot, rio, gtk, nvim, fuzzel, cava, …
```

`theme-engine/targets.toml` define qué proceso se recarga y con qué señal o
comando. Si se añade un destino nuevo, se registra ahí y se crea su plantilla
en `theme-engine/templates/`.

## Notas

- `SUPER+space` abre Aspire Menu; `ALT+space` abre el lanzador Rofi.
- `SUPER+p` y el clic en `battery#bat1` abren el mismo menú de perfiles de
  energía.
- `SUPER+x` abre el powermenu Rofi heredado; el powermenu de Aspire Menu es
  otra acción (`System/powermenu.sh`).
- El menú lee `menu.toml` al abrirse, sin recompilar. Si cambias el código
  Rust, ejecuta `~/.dots/build.sh aspire-menu`.
- `~/.config/bg-engine/` es un vestigio legacy; el estado real está en
  `~/.config/color-engine/`. No crear archivos en `bg-engine`.
- El antiguo laboratorio `~/Proyectos/Mangowm_dots/` está obsoleto: el árbol
  vivo es `~/.dots/` + `~/.config/` (y este repositorio como fuente).
