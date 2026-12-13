# 02 — Estructura general actual

Cómo está organizado el repositorio y la configuración en uso.
Todo lo de esta página está verificado contra el sistema real (noviembre 2026).

---

## Árbol real de `.dots/` (sistema vivo)

```
.dots/
├── Manual/               # Este manual
├── aspire/
│   ├── core/             # Crate compartido: motor de color + lectura de paleta
│   │   ├── Cargo.toml
│   │   └── src/ (lib.rs, colors.rs, theme_engine.rs)
│   ├── graph/            # Crate compartido: capa gráfica (tiny-skia, cosmic-text, inotify del tema)
│   ├── aspire-bg/        # Selector de fondos
│   ├── aspire-clip/      # Portapapeles con preview (Rust+SCTK/tiny-skia)
│   ├── aspire-menu/      # Menú global (Rust+SCTK/tiny-skia)
│   │   ├── actions/      # Acciones: Apps/ Settings/ Style/ Utils/ Install/ Remove/ Update/ Extras/ System/
│   │   ├── lib/          # Helpers compartidos (clamp/desaturate)
│   │   ├── menu.toml     # Definición del menú (fuente de verdad del menú)
│   │   └── src/          # Código Rust
│   ├── aspire-tui/       # Código de aspire-tools (TUI)
│   └── aspire-themes/    # Selector de temas Aspire
├── assets/               # Wallpapers, fuentes, waybar-themes/
├── bin/                  # Staging generado por build.sh (todas las apps)
├── build.sh              # Compila las apps aspire y las enlaza en ~/.local/bin
├── greetd/               # aspire-greeter: login Wayland, configuración e instalación
└── scripts/              # Scripts legacy, lib.sh y rofi/ (lógica de menús; ver parte 11)
```

`aspire-files` queda fuera de la documentación funcional; su reemplazo
previsto es `favnyr` (parte 06). El código antiguo permanece durante la
transición.

La ubicación y el estado de los scripts de sesión y de Aspire Menu se
describen en [11-scripts.md](11-scripts.md).

## Configuración en `~/.config/`

Cada programa lee su carpeta. Las que manda este dotfile:

```
~/.config/
├── mango/          # config.toml es la configuración activa; incluye env/bind/rule/monitor/tag
├── rofi/           # config.rasi, launchers/, applets/, powermenu/, fonts/ y extra/
├── rofi-menu/      # menu.toml ← symlink al del repo (fuente de verdad)
├── aspire-menu/    # (reservado; hoy vacío)
├── waybar/         # config.jsonc enlaza al tema activo; style.css importa la paleta
│                   # y el CSS del tema; current guarda el slug seleccionado
├── mangobar/       # (desinstalado; binario /usr/bin/mangobar aún presente pero OFF)
├── mako/ rio/ foot/ kitty/ alacritty/ ghostty/
├── aspire-bg/ tinty/
├── color-engine/         # Estado de la paleta Tinty
├── favnyr/                 # gestor de archivos principal (config.toml)
├── yazi/                   # gestor de archivos secundario (terminal)
├── color-engine/   # active, last-wallpaper, tinty-theme, mango-focuscolor.conf, ...
├── theme-engine/   # colors.rasi, colors.css (generados por aspire-bg)
├── fish/ nvim/ micro/ btop/ fastfetch/ cava/ mpv/
├── gtk-3.0/ gtk-4.0/ fontconfig/
└── ...             # resto de apps (thunar, pcmanfm, chromium, ...)
```

Las fuentes de temas de Waybar están en
`~/.dots/assets/waybar-themes/` y `~/.dots/assets/custom-themes/`.
El selector Aspire aplica el tema elegido y reinicia Waybar; actualmente
`current` indica `simple-bar`.

La anatomía de los paquetes y el selector de temas se documentan en
**[12 — aspire-themes](12-aspire-themes.md)**. La página 07 conserva solo
la referencia de la API de Wallhaven.

En Mango, `config.toml` es el punto de entrada y contiene la configuración
general; a su vez incluye los cinco TOML activos (`env.toml`, `bind.toml`,
`monitor.toml`, `tag.toml` y `rule.toml`). Los antiguos `config.conf`,
`bind.conf`, `env.conf`, `monitor.conf` y `tag.conf` se eliminaron para
dejar una sola fuente de verdad.


## Archivos de estado (los lee el menú y los programas)

| Archivo | Ejemplo real | Quién lo escribe |
|---|---|---|
| `~/.config/color-engine/active` | `tinty` | `aspire-core` |
| `~/.config/color-engine/tinty-theme` | `base16-aspire-everforest-dark` | Aspire BG |
| `~/.config/color-engine/last-wallpaper` | ruta del fondo | `aspire-bg` |
| `~/.config/rofi/launcher_activo` | `style1` | Style → Launcher → Selector |
| `~/.config/rofi/powermenu_activo` | `style3` | Style → Powermenu → Selector |
| `~/.config/theme-engine/colors.{rasi,css}` | paleta generada | `aspire-core::theme_engine` |
| `~/.config/aspire-bg/config.ini` | backend, carpeta, fondo, fill, sort, color | `aspire-bg` |

Nota: `~/.config/bg-engine/` es un vestigio legacy; el código lee ambos pero
`color-engine/` es la fuente real. No crear archivos en `bg-engine`.

## Sistema vivo único (importante)

Hay **un solo árbol de trabajo**: `~/.dots/` + `~/.config/`. Ahí se edita,
se compila y se despliega. El antiguo laboratorio `~/Proyectos/Mangowm_dots/`
(remoto `zxvsho/Mangowm_dots`) quedó **obsoleto**: no se usa ni se
sincroniza; su valor es solo el historial git de referencia.

Binarios vivos en `~/.local/bin/` (verificado noviembre 2026):

- `~/.dots/build.sh` compila los crates de aplicación disponibles en
  `aspire/` y los deja en `~/.dots/bin/<app>`.
- `~/.local/bin/<app>` es un **symlink** a `~/.dots/bin/<app>`; el repo no
  versiona binarios, solo el código y el script de compilación.

```bash
~/.dots/build.sh              # compila todas las apps y crea los symlinks
~/.dots/build.sh aspire-bg    # compila solo una app
~/.dots/build.sh --no-link    # compila sin tocar ~/.local/bin
```

`~/.dots/build.sh` reemplaza al antiguo flujo de compilar cada crate a mano.
Los binarios no se suben al repositorio: se generan al instalar o al
ejecutar `build.sh` en la máquina.

`~/.config/rofi-menu/menu.toml` es un enlace simbólico a
`~/.dots/aspire/aspire-menu/menu.toml` (fuente única de verdad). Edita ese archivo;
se lee al abrir el menú, sin recompilar.

## Binds activos de Mango (en `~/.config/mango/bind.toml`)

```
ALT+espacio      → pkill -x aspire-menu || ~/.local/bin/aspire-menu   (toggle)
ALT+f            → maximiza en el área de trabajo, conservando decoración
ALT+Tab          → carrusel Overcircle de ventanas de todos los tags
ALT+SHIFT+f      → alterna pantalla completa
ALT+p            → alterna pantalla completa
SUPER+n          → cambia al siguiente diseño de ventanas
SUPER+v          →  pkill -x aspire-clip || ~/.local/bin/aspire-clip   (toggle)
SUPER+t          →  pkill -x aspire-themes || ~/.local/bin/aspire-themes (toggle)
SUPER+espacio    →  Apps/launcher.sh (Rofi drun con launcher_activo)
SUPER+w          →  pkill -x aspire-bg || ~/.local/bin/aspire-bg       (selector de fondos)
SUPER+x          →  ~/.dots/scripts/rofi/powermenu.sh                   (powermenu legacy)
SUPER+p          →  ~/.dots/scripts/rofi/power-profiles/power-profiles.sh (menú Rofi de perfiles)
SUPER+SHIFT+l          →  ~/.dots/aspire/aspire-menu/actions/System/lock.sh
SUPER+SHIFT+e          →  wlogout
SUPER+SHIFT+s    →  screenshot región (solo portapapeles)
Print            →  screenshot pantalla completa (solo portapapeles)
SUPER+CTRL+s     →  screenshot región (portapapeles + disco)
SUPER+CTRL+Print →  screenshot pantalla completa (portapapeles + disco)
SUPER+q          →  alterna waybar (matar/lanzar)
SUPER+ALT+b      →  selector de tema Waybar (MenuBar/selector.sh)
SUPER+CTRL+Return→  mmsg dispatch reload_config
```

En `ALT+Tab`, mantén `Alt` pulsado y toca `Tab` para recorrer el carrusel
Overcircle con las ventanas de todos los tags del monitor actual; al soltar
`Alt`, Mango selecciona la ventana enfocada.
La etiqueta que aparece debajo de las ventanas se oculta con
`title_message_bar_height = 0` en `config.toml`.

Los menús de Rofi no tienen animación ni sombra: se desactivan
`no_animation` y `no_shadow` para `app_id = "Rofi"` y la capa `rofi`
en `rule.toml`.

## Cambiar el diseño de las ventanas

`SUPER+n` ejecuta `switch_layout`: cada pulsación avanza al siguiente diseño y,
al llegar al final, vuelve al primero. La secuencia se define en
`circle_layout` dentro de `~/.config/mango/config.toml`; ahora incluye los 14
layouts admitidos por Mango 0.18.6:

`tile`, `scroller`, `grid`, `monocle`, `deck`, `center_tile`, `right_tile`,
`vertical_scroller`, `vertical_tile`, `vertical_grid`, `vertical_deck`,
`dwindle`, `fair` y `vertical_fair`.

Para cambiar el orden o excluir alguno, edita esa lista y recarga Mango con
`SUPER+CTRL+Return`. También hay binds directos para seleccionar `tile`
(`CTRL+SUPER+i`) y `scroller` (`CTRL+SUPER+l`). Consulta la
[referencia de layouts de Mango 0.18.6](https://github.com/mangowm/mango/blob/0.18.6/docs/window-management/layouts.md)
para ver cómo organiza cada uno las ventanas.

Aspire Menu reemplazó la interfaz jerárquica antigua de Rofi. El script
(`scripts/rofi/menu.sh`) y el tema (`rofi-menu.rasi`) de aquel menú se
eliminaron; su diseño quedó como referencia en
`~/.config/rofi/extra/menu-design.rasi`. Los detalles de los modos, scripts, temas y atajos de Rofi están
en [08-rofi.md](08-rofi.md).

## Flujo de color

```
Aspire BG selecciona o aplica un esquema Tinty, y restaura o cambia el fondo.
        │
        ▼
esquema activo en ~/.config/color-engine/tinty-theme
        │
        ▼
aspire-core::theme_engine: 7 colores canónicos
        │
        ├── ~/.config/theme-engine/colors.{rasi,css} → rofi, mangobar, aspire-*
        ├── mango (root/border/focus/urgent…), mako
        └── plantillas de terminales y apps configuradas

Al cambiar el fondo desde Aspire BG, la paleta Tinty se conserva.
Los esquemas base16/base24 se pueden crear y aplicar desde Aspire BG; Tinty
mantiene el catálogo de esquemas.

El borde enfocado de Mango toma `focus` de la paleta Tinty; si no está definido,
usa `base0D`. Un paquete puede sobrescribirlo definiendo
`focus` en su `colors.toml`; si no lo define, `focus = selected` — es decir, el
mismo color que usan los bordes de aspire-menu y aspire-clip para su panel.
`aspire-core` actualiza `focus_color` y `urgent_color` en
`~/.config/mango/config.toml` conservando comentarios, y luego recarga Mango.
```

`theme_engine.rs` vive en `aspire-core` y lo usa Aspire BG; ya no hay
`color-engine.sh`, `cambio_color.sh` ni cadenas de scripts de color.

## Convenciones

| Regla | Descripción |
|---|---|
| `aspire-menu/actions/<Categoria>/` | Acciones del menú, PascalCase (`Style`, `Utils`, `System`) |
| `aspire-menu/lib/` | Código compartido; nunca se invoca directo desde el menú |
| `~/.config/` | Solo archivos estáticos de config, sin lógica |
| `themes/` | Paquetes de tema autocontenidos |
| `local/` | Gitignored: por máquina y secretos |
| Scripts de acción | `set -euo pipefail`, `SCRIPT_DIR` con defecto a `~/.dots/aspire/aspire-menu`, `exit 0` |

## Mango 0.18.0: claves con guion bajo

Desde la 0.18.0 las claves usan `snake_case` (`border_color`,
`focus_color`, `window_rule`, `layer_rule`, `tag_rule`, `exec_once`,
`key_mode`, …). Las viejas sin guion se ignoran en silencio. Tras
editar `~/.config/mango/`, validar con `mango -p` (debe dar 0
errores) y recargar con `mmsg dispatch reload_config` o
`SUPER+CTRL+Return`. Respaldo previo a la migración en
`~/.config/mango/bak-018/`. Opciones eliminadas en la 0.18.0
(comentadas como `REMOVED-018`): `ov_tab_mode`, `ov_no_resize`,
`syncobj_enable`. En reglas, además: `appid`→`app_id`,
`isfloating`→`is_floating`, `isnoborder`→`no_border`,
`isnosizehint`→`no_size_hint`, `isterm`→`is_term`,
`istagsilent`→`is_tag_silent`, `nofadein/out`→`no_fade_in/out`,
`globalkeybinding`→`global_key_binding`, y `is_unglobal` no existe
más (se quitó dejando el `is_overlay` que ya estaba). Referencia:
wiki `mangowm/mango` → página `rules`.

## Scripts heredados (`~/.dots/scripts/`)

El directorio `~/.dots/scripts/` conserva scripts bash antiguos.
En relación con Rofi:

- `rofi_menu_selector.sh` se eliminó junto con el atajo `SUPER+s`.
- `rofi/powermenu.sh` (bind `SUPER+x`) está conectado y lee
  `~/.config/rofi/powermenu_activo`.
- `rofi/menu.sh` y `rofi-menu.rasi` se eliminaron; su diseño se conserva en
  `~/.config/rofi/extra/menu-design.rasi`. El menú vigente es Aspire Menu.
- `rofi/applets/` conserva la lógica de los applets (incluido
  `battery-limit.sh`); sus temas `.rasi` viven en `~/.config/rofi/`. El
  selector de portapapeles propio se eliminó: Aspire Menu ya trae
  `Utils/clipboard.sh`.
- `Utils/status-bar-selector.sh` y `foot-osc-reload.sh` se eliminaron por
  no usarse (el atajo de barras abre el selector de temas Waybar).

Para el lanzador, selectores `dmenu` y sus temas, consulta
[08-rofi.md](08-rofi.md). Las acciones vigentes de Aspire Menu están en
`~/.dots/aspire/aspire-menu/actions/`.

## Notas

- `SUPER+espacio` abre el lanzador Rofi `drun` con el tema activo.
- `SUPER+x` apunta a `rofi/powermenu.sh`; los detalles de sus temas están en
  [08-rofi.md](08-rofi.md).
- `SUPER+SHIFT+l` y `SUPER+SHIFT+s` apuntan a
  `~/.dots/aspire/aspire-menu/actions/...`, que sí existen.
- **Capturas** (`actions/Utils/screenshot.sh`): siempre copian al
  portapapeles. Con `-save` además archivan en `~/Imágenes/Screenshots`
  (se crea con `mkdir -p` si falta; `$SCREENSHOT_DIR` sobreescribe el
  destino). Sin `-save`, **solo** portapapeles. La selección de área
  usa slurp sin atenuado (fondo/relleno transparentes, borde fino) y
  espera 0.1 s antes de `grim` para que el compositor retire el overlay.
  Acepta `region|full|region-save|full-save`. Binds: `SUPER+SHIFT+s` /
  `Print` = solo portapapeles; `SUPER+CTRL+s` / `SUPER+CTRL+Print` =
  portapapeles + disco. La entrada "Screenshot" del menú ejecuta el
  modo `region` (solo portapapeles).
- `ALT+espacio` abre Aspire Menu; no es el atajo del lanzador Rofi.
