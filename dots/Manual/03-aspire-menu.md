# 03 — aspire-menu

Todo lo del menú global vive aquí: qué es, cómo se compila e instala,
cómo se configura (`menu.toml`), **niveles**, qué lanza cada nivel, reglas
de Mango y problemas comunes.

---

## Qué es y estado actual

- Binario único en Rust con **SCTK + tiny-skia + cosmic-text** como capa
  **layer-shell** (`zwlr-layer-shell-v1`). Sin GTK: renderizado 2D propio
  sobre `wl_shm`.
- Se lanza **bajo demanda** y muere al usarse. Nada residente.
- Lee `menu.toml` (fuente única de verdad), muestra niveles navegables con
  búsqueda difusa y ejecuta el script/acción de cada elemento.
- Alto dinámico con animación leve (160 ms, ease-out cúbico); teclado
  exclusivo; Escape cierra.
- Recarga la paleta del theme-engine **en vivo** (inotify sobre
  `~/.config/theme-engine`).
- La opción seleccionada no pinta una caja de fondo: cambia el tono de la
  fuente (color de acento) y la pone en negrita.
- Fuente del código: `~/.dots/aspire/aspire-menu/`.
- Aspire Menu es independiente de Rofi; algunas acciones invocan
  `rofi -dmenu`. El lanzador y sus temas se documentan en
  [08-rofi.md](08-rofi.md).

---

## Compilar, probar y desplegar

```bash
~/.dots/build.sh aspire-menu
cd ~/.dots/aspire/aspire-menu
cargo test                      # tests unitarios
timeout 3 ~/.local/bin/aspire-menu   # 124 = abre bien
```

Dependencias: toolchain Rust, `smithay-client-toolkit`, `tiny-skia`,
`cosmic-text`, `libc`. No requiere GTK4.

---

## Configuración: `menu.toml`

Fuente: `~/.dots/aspire/aspire-menu/menu.toml`. `~/.config/rofi-menu/menu.toml`
es un enlace simbólico a ese archivo. También se puede forzar otra ruta con
`ASPIRE_MENU_CONFIG`. Se lee al abrir; no hace falta recompilar.

El archivo define **niveles** (`[levels.<id>]`) y un mapa de **acciones**
(`[actions]`). Cada nivel tiene `prompt`, `parent` e `items`. Los items son
de tipo:

- `action`: ejecuta una acción del mapa `[actions]`.
- `submenu`: abre otro nivel (`target`).
- `toggle`: alterna un estado (`state_key` / `state_on`).

Ejemplo mínimo:

```toml
[levels.root]
prompt = "Go"
parent = ""
items = [
  { type = "action", label = "Apps", icon = "󰀻", action = "apps_launcher" },
  { type = "submenu", label = "Settings", icon = "󰒓", target = "settings" },
]

[actions]
apps_launcher = { type = "spawn", cmd = "~/.dots/aspire/aspire-menu/actions/Apps/launcher.sh" }
```

---

## Niveles del menú (definición)

| Nivel | Qué es | Qué hace | Qué lanza |
|---|---|---|---|
| **root** | Raíz (`[levels.root]`) | Muestra las categorías principales. | Acciones o submenús. |
| **settings** | Ajustes del sistema | Monitores, teclado, Bluetooth, red. | Scripts de `actions/Settings/` (varios pendientes). |
| **style** | Estilo visual | Submenús de fondo, motor, tema, launcher, powermenu, barra, fuente, custom. | Subniveles. |
| **background** | Fondos | Selector, aleatorio, recolorear, temas base16/base24. | `aspire-bg` y scripts. |
| **engine** | Motor de color | Selector, toggle Matugen/Tinty. | `aspire-bg --set-engine …` y selector. |
| **theme** | Temas | Selector, aplicar, temas custom. | Scripts de `actions/Style/Theme/`. |
| **theme_custom** | Temas custom | Crear nuevo tema. | Script de creación (pendiente). |
| **launcher** | Lanzador | Selector y aplicar launcher. | Scripts de `actions/Style/Launcher/`. |
| **powermenu** | Powermenu | Selector y aplicar powermenu. | Scripts de `actions/Style/Powermenu/`. |
| **menubar** | Barra | Selector y aplicar tema Waybar. | `actions/Style/MenuBar/selector.sh`. |
| **font** | Fuente | Selector y vista previa. | `actions/Style/Font/selector.sh` (vista previa pendiente). |
| **custom** | Personalización | Colores, CSS, crear tema. | Scripts pendientes. |
| **utils** | Utilidades | Captura, portapapeles, color picker, calculadora, emoji. | Scripts existentes/pendientes. |
| **install** | Instalación | Paquetes, fuentes, temas, tienda. | `actions/Install/store.sh` y pendientes. |
| **remove** | Eliminación | Paquetes, huérfanos, caché. | Scripts pendientes. |
| **update** | Actualización | Sistema, dotfiles, temas. | `actions/Update/*.sh`. |
| **extras** | Extras | Juegos, media, herramientas. | Scripts pendientes. |
| **system** | Sistema | Powermenu, bloqueo, salir, reiniciar, apagar. | `actions/System/*.sh`. |

### Reglas de acción

- `action = "exec"` → `target` es un comando/binario.
- `action = "script"` → `target` es una ruta a script bash.
- En el formato actual (`[actions]`): `type = "spawn"` lanza un comando;
  `type = "internal"` ejecuta una acción interna (`quit`, `reload`).

---

## Acciones disponibles (resumen)

Acciones con script existente:

| Acción | Script |
|---|---|
| `apps_launcher` | `actions/Apps/launcher.sh` |
| `bg_selector` | `/usr/local/bin/aspire-bg` (binario) |
| `bg_random` | `aspire-bg --random` |
| `bg_colors` | `aspire-bg --apply-colors` |
| `engine_selector` | `actions/Style/Engine/selector.sh` |
| `engine_matugen` / `engine_tinty` | `aspire-bg --set-engine …` |
| `theme_selector` | `actions/Style/Theme/selector.sh` |
| `menubar_selector` / `menubar_apply` | `actions/Style/MenuBar/selector.sh` |
| `font_selector` | `actions/Style/Font/selector.sh` |
| `launcher_selector` | `actions/Style/Launcher/selector.sh` |
| `powermenu_selector` | `actions/Style/Powermenu/selector.sh` |
| `utils_screenshot` | `actions/Utils/screenshot.sh` |
| `utils_clipboard` | `actions/Utils/clipboard.sh` |
| `system_powermenu` / `lock` / `logout` / `reboot` / `shutdown` | `actions/System/*.sh` |
| `update_system` / `update_dotfiles` / `update_themes` | `actions/Update/*.sh` |
| `install_store` | `actions/Install/store.sh` |

Acciones **pendientes** (script no existe aún):

- Settings: `monitors`, `keyboard`, `bluetooth`, `network`.
- Theme: `apply`, `create`.
- Launcher/Powermenu: `apply`.
- Font: `preview`.
- Custom: `colors`, `css`, `create-theme`.
- Utils: `color-picker`, `calculator`, `emoji`.
- Install: `packages`, `fonts`, `themes`.
- Remove: `packages`, `orphans`, `cache`.
- Extras: `games`, `media`, `tools`.

Al completar cada nivel, crear el script correspondiente en
`actions/<Categoria>/` y añadir su entrada en `[actions]`.

---

## Scripts Bash integrados

Los scripts de Bash que ya usas y se pueden integrar. Guárdalos en
`~/.dots/scripts/` o en `actions/` y hazlos ejecutables:

```bash
chmod +x ~/.dots/aspire/aspire-menu/actions/**/*.sh
```

---

## Reglas de MangoWM (binds)

El menú se lanza bajo demanda desde un bind de MangoWM.

En `~/.config/mango/bind.toml`:

```toml
[bind.default]
"SUPER+space" = "spawn_shell,pkill -x aspire-menu || ~/.local/bin/aspire-menu"
```

Cierre automático al usar una acción.

---

## Cómo aprender cualquier herramienta (método)

1. `programa --help` (o `-h`) para uso rápido.
2. `man programa` para el detalle.
3. Mirar su carpeta en `~/.config/` — los ficheros comentados enseñan más que los wikis.
4. Probarla desde `aspire-menu` o desde terminal antes de atarla a un bind.

## Opciones del primer nivel (`root`)

El menú principal se abre con **`SUPER+space`** (o `SUPER+Shift+space` para
el lanzador directo). Cada entrada del nivel `root` lleva a un submenú o
ejecuta una acción. Estas son las opciones de primer nivel y lo que controlan.

### Apps

Lanza el **lanzador de aplicaciones** (`rofi drun`) con el tema activo.
Es la única entrada de tipo `action` en la raíz: no abre submenú, ejecuta
directamente `apps_launcher`.

### Settings

Ajustes rápidos del sistema:

| Opción | Acción |
|---|---|
| Monitors | Configuración de monitores. |
| Keyboard | Layout y opciones de teclado. |
| Bluetooth | Emparejamiento y dispositivos Bluetooth. |
| Network | Conexiones de red. |

### Style

Centro de control visual del dotfile. Casi todo lo que cambia colores,
fuentes o apariencia vive aquí.

| Submenú | Qué controla |
|---|---|
| Background | Selector, aleatorio, recolorear y temas base16/base24 (`aspire-bg`). |
| Engine | Matugen (color dinámico) vs Tinty (gestores de tema). |
| Theme | Selector de temas Tinty, aplicar y temas personalizados. |
| Launcher | Tipo/estilo de Rofi y aplicación. |
| Powermenu | Estilo del powermenu Rofi y aplicación. |
| Menu Bar | Tema de Waybar y reinicio. |
| Font | Familia Nerd Font y vista previa. |
| Custom | Colores, CSS y creación de temas. |

Ver también [07 — theme-engine](07-theme-engine.md) y [12 — aspire-themes](12-aspire-themes.md).

### Utils

Utilidades rápidas: Screenshot, Clipboard, Color Picker, Calculator, Emoji,
Night Light.

### Install

Instalación de software y recursos: Packages, Fonts, Themes, Store.

### Remove

Limpieza: Packages, Orphans, Cache.

### Update

Actualización: System, Dotfiles, Themes.

### Extras

Accesos adicionales: Games, Media, Tools.

### Tools

Herramientas sueltas: Color Picker, Calculator.

### System

Acciones de sesión y energía: Shutdown, Reboot, Suspend, Logout, Lock.

### Navegación

- `↑`/`↓` o `Alt/Super+j`/`Alt/Super+k`: mover selección.
- `Enter`: activar. (`Alt/Super+l` ahora solo mueve.)
- `Alt/Super+h` o `Esc`: retroceder/cerrar.
- Escribir filtra la lista (búsqueda difusa).
- En `Style › Engine`, las opciones `Dynamic Color` y `Theme Managers`
  son toggles que cambian el motor de color (`matugen`/`tinty`).
