# 11 — Scripts: ubicación y función

Guía de los scripts que participan en la sesión actual. La configuración de
Mango enlaza atajos a scripts, `autostart.sh` inicia servicios al entrar y
`menu.toml` conecta acciones de Aspire Menu con sus archivos. Que una acción
aparezca en `menu.toml` no garantiza que su script exista; aquí se indican
los archivos encontrados y su uso conocido.

## Ubicaciones principales

| Ruta | Uso |
|---|---|
| `~/.config/mango/autostart.sh` | Arranque de servicios de la sesión Mango. |
| `~/.config/mango/scripts/` | Utilidades llamadas por atajos y scripts de Mango. |
| `~/.dots/aspire/aspire-menu/actions/` | Acciones Bash agrupadas por categoría para Aspire Menu. |
| `~/.dots/scripts/` | Scripts antiguos, utilidades manuales y helpers compartidos. |
| `~/.dots/build.sh` | Compila aplicaciones Rust de `~/.dots/aspire/` y prepara sus enlaces. |

Las rutas activas se configuran principalmente en
[`bind.toml`](../../.config/mango/bind.toml),
[`config.toml`](../../.config/mango/config.toml) y
[`menu.toml`](../aspire/aspire-menu/menu.toml).

## Inicio de sesión

`config.toml` ejecuta
[`autostart.sh`](../../.config/mango/autostart.sh) con `exec_once`. El script
inicia el portal Wayland, el agente polkit y Mako; restaura el fondo y los
colores con `aspire-bg --restore`; inicia Waybar y WOB; configura `xrdb`, y
mantiene el portapapeles con `wl-clip-persist` y dos observadores de
`wl-paste` que guardan texto e imágenes en `cliphist`.

El mismo script crea `/tmp/wobpipe`. Los controles de volumen, micrófono y
brillo escriben ahí el nivel actual para que WOB lo muestre.

## Scripts llamados por atajos de Mango

| Script | Atajo | Función |
|---|---|---|
| [`volume.sh`](../../.config/mango/scripts/volume.sh) | Teclas multimedia de volumen y `SUPER+F1/F2/F3` | Sube, baja o silencia PipeWire con `wpctl`; actualiza WOB. |
| [`mic.sh`](../../.config/mango/scripts/mic.sh) | `XF86Launch6` | Alterna el mute del micrófono y actualiza WOB. |
| [`brightness.sh`](../../.config/mango/scripts/brightness.sh) | `XF86MonBrightnessUp/Down` | Ajusta el brillo con `brightnessctl` y actualiza WOB. |
| [`wob-restart.sh`](../../.config/mango/scripts/wob-restart.sh) | Automático al cambiar de tema | Reinicia WOB para releer `wob.ini` y conserva el FIFO `/tmp/wobpipe`. |
| [`close-tui.sh`](../../.config/mango/scripts/close-tui.sh) | `Escape` en el modo TUI de Mango | Cierra con `smartkillclient` solo las TUIs Aspire reconocidas. |
| [`lock.sh`](../aspire/aspire-menu/actions/System/lock.sh) | `SUPER+SHIFT+l` | Bloquea con `swaylock` y el fondo configurado en Aspire BG. |
| [`screenshot.sh`](../aspire/aspire-menu/actions/Utils/screenshot.sh) | `SUPER+SHIFT+s`, `Print`, `SUPER+CTRL+s/Print` | Captura área o pantalla; copia al portapapeles y, con los atajos `CTRL`, también guarda en disco. |
| [`MenuBar/selector.sh`](../aspire/aspire-menu/actions/Style/MenuBar/selector.sh) | `SUPER+ALT+b` | Elige y aplica un tema de Waybar, y reinicia la barra. |
| [`launcher.sh`](../aspire/aspire-menu/actions/Apps/launcher.sh) | `ALT+space` | Abre Rofi `drun` con el tema guardado en `launcher_activo`. |
| [`power-profiles.sh`](../assets/rofi/applets/power/power-profiles.sh) | Clic en `battery#bat1` y opción del applet | Menú Rofi para elegir y aplicar los 3 perfiles de energía. |

## Acciones de Aspire Menu

Las acciones viven bajo `~/.dots/aspire/aspire-menu/actions/`; los
subdirectorios describen su categoría.

| Categoría / script | Qué hace |
|---|---|
| `Apps/launcher.sh` | Abre el lanzador de aplicaciones Rofi. |
| `Style/Engine/selector.sh` | Elige Matugen o Tinty. |
| `Style/Theme/selector.sh` | Muestra los temas de Tinty para elegir uno. |
| `Style/Launcher/selector.sh` | Elige el tipo y estilo del lanzador y actualiza `launcher_activo`. |
| `Style/Powermenu/selector.sh` | Elige el estilo del powermenu y actualiza `powermenu_activo`. |
| `Style/Font/selector.sh` | Elige una familia Nerd Font y actualiza los archivos de fuente correspondientes. |
| `Style/MenuBar/selector.sh` | Selector de temas de Waybar; detalle en [09-aspire-tools.md](09-aspire-tools.md). |
| `Utils/screenshot.sh` | Captura área o pantalla; admite `region`, `full`, `region-save` y `full-save`. |
| `Utils/clipboard.sh` | Selecciona una entrada de `cliphist` con Rofi y la copia con `wl-copy`. |
| `System/lock.sh` | Bloqueo compartido por `SUPER+SHIFT+l`, Aspire Menu y ambos powermenues; usa el fondo de Aspire BG. |
| `System/powermenu.sh` | Powermenu de Aspire Menu; sus acciones incluyen bloqueo, salir, reiniciar y apagar. |
| `System/logout.sh`, `reboot.sh`, `shutdown.sh` | Salir de Mango, reiniciar o apagar. |
| `Install/store.sh` | Interfaz FZF para buscar, instalar, inspeccionar, actualizar o quitar paquetes. |
| `Update/system.sh` | Actualiza paquetes del sistema y Flatpak en una terminal Rio. |
| `Update/dotfiles.sh` | Intenta actualizar `~/.dots` con `git pull --ff-only` si es un repositorio Git. |
| `Update/themes.sh` | Copia los temas base al directorio local de temas cuando existe el origen. |

`Style/Background/matugen.sh` es un helper que delega en
`aspire-bg --apply-colors`. Los scripts `lib/clamp-saturation.sh` y
`lib/desaturate-color.sh` son helpers de color, no acciones para ejecutar
directamente.

El powermenu heredado de Rofi, [`rofi_powermenu.sh`](../scripts/rofi_powermenu.sh),
se mantiene ligado a `SUPER+x`; su opción Lock delega en `System/lock.sh`.
Los selectores de Rofi y su estado se describen en [08-rofi.md](08-rofi.md).

## Scripts de `~/.dots/scripts/`

| Script | Estado / función |
|---|---|
| `rofi_powermenu.sh` | En uso con `SUPER+x`; powermenu Rofi heredado. |
| `rofi_menu_selector.sh` | Sigue ligado a `SUPER+s`, pero intenta abrir `rofi_style_selector.sh`, que no existe; está incompleto. |
| `foot-osc-reload.sh` | Utilidad manual para recargar la configuración OSC de Foot. |
| `lib.sh` | Define helpers compartidos; `build.sh` lo carga con `source`, no se ejecuta por separado. |
| `rofi-menu.sh` | Script del menú jerárquico antiguo; Aspire Menu lo reemplazó. |
| `Utils/status-bar-selector.sh` | Selector heredado de barras; el atajo actual abre el selector de temas Waybar. |

## Scripts de Mango no conectados actualmente

En `~/.config/mango/scripts/` también hay utilidades que no aparecen en los
atajos activos ni en `autostart.sh`:

- `config_check.sh`: muestra en una notificación la salida de `mango -p`.
- `virmon.sh`: crea o alterna una salida virtual y el servicio Sunshine.
- `idle.sh`: configura `swayidle` para apagar o atenuar la pantalla; no lo
  inicia el `autostart.sh` actual.
- `exitdim.sh` y `restart_wlsunset.sh`: hooks usados por `idle.sh`; al no
  iniciarse esa cadena, no están activos automáticamente.

## Compilación

[`build.sh`](../build.sh) compila los crates de aplicación disponibles en
`~/.dots/aspire/`, los deja en `~/.dots/bin/` y normalmente actualiza los
enlaces de `~/.local/bin/`. Ejemplos:

```bash
~/.dots/build.sh
~/.dots/build.sh aspire-bg
~/.dots/build.sh --dry-run
```

Para cambiar un atajo, edita `~/.config/mango/bind.toml`; para cambiar qué
acción ejecuta Aspire Menu, revisa `menu.toml` y confirma que el archivo
referenciado exista.
