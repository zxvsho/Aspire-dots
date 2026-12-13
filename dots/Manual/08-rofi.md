# 08 — Rofi: modos, scripts y temas

Rofi es el lanzador de aplicaciones y el proveedor de listas interactivas
(`dmenu`) del entorno. El menú global Aspire es otra aplicación: su interfaz
no se dibuja con Rofi, aunque varias de sus acciones lo invocan. Para el
menú Aspire, consulta [03-aspire-menu.md](03-aspire-menu.md).

## Modos disponibles

`~/.config/rofi/config.rasi` declara estos modos:

| Modo | Uso |
|---|---|
| `drun` | Aplicaciones instaladas que tienen una entrada `.desktop`. Es el modo usado por el lanzador. |
| `run` | Ejecutar un comando escrito en la entrada. |
| `filebrowser` | Recorrer archivos y directorios. |
| `window` | Buscar y cambiar a una ventana abierta. |

Los modos integrados se pueden abrir con `rofi -show <modo>`. El modo
`-dmenu` es distinto: recibe una lista por la entrada estándar y devuelve la
opción elegida. Lo usan los selectores y menús de scripts para mostrar temas,
fuentes, acciones de energía, el portapapeles y otras listas.

El antiguo menú jerárquico de Rofi (modo `menu:<script>`) se eliminó: ni
su script (`rofi/menu.sh`) ni su tema (`selector/rofi-menu.rasi`) siguen en
disco. Su diseño se conservó como referencia reutilizable en
[`extra/menu-design.rasi`](../../.config/rofi/extra/menu-design.rasi). El
menú global actual es Aspire Menu.

## Atajos y flujos actuales

Los atajos se definen en
[`bind.toml`](../../.config/mango/bind.toml):

| Atajo | Acción |
|---|---|
| `ALT+space` | Abre el lanzador `drun` con el tema guardado en `launcher_activo`. |
| `SUPER+space` | Abre Aspire Menu. |
| `SUPER+x` | Ejecuta el powermenu Rofi heredado. |
| `SUPER+p` | Abre el menú Rofi de perfiles de energía (`scripts/rofi/power-profiles/`), el mismo que el clic del módulo de batería. |
| `SUPER+ALT+b` | Abre con Rofi el selector de temas de Waybar. |

Desde Aspire Menu también se usan estas acciones:

| Acción | Script | Función |
|---|---|---|
| Lanzador de aplicaciones | [`Apps/launcher.sh`](../aspire/aspire-menu/actions/Apps/launcher.sh) | Lee `launcher_activo` y ejecuta `rofi -show drun` con el `.rasi` elegido. |
| Sistema → Powermenu | [`System/powermenu.sh`](../aspire/aspire-menu/actions/System/powermenu.sh) | Presenta las acciones de energía con `rofi -dmenu` y el tema activo del powermenu. |
| Utilidades → Portapapeles | [`Utils/clipboard.sh`](../aspire/aspire-menu/actions/Utils/clipboard.sh) | Muestra `cliphist list` con `rofi -dmenu`; copia la selección con `wl-copy`. |
| Style → Launcher | [`Style/Launcher/selector.sh`](../aspire/aspire-menu/actions/Style/Launcher/selector.sh) | Elige uno de dieciséis estilos y escribe `launcher_activo`. |
| Style → Powermenu | [`Style/Powermenu/selector.sh`](../aspire/aspire-menu/actions/Style/Powermenu/selector.sh) | Elige uno de cinco estilos y escribe `powermenu_activo`. |
| Style → Engine | [`Engine/selector.sh`](../aspire/aspire-menu/actions/Style/Engine/selector.sh) | Elige el motor de color con `dmenu`. |
| Style → Theme | [`Theme/selector.sh`](../aspire/aspire-menu/actions/Style/Theme/selector.sh) | Elige un tema de Tinty con `dmenu`. |
| Style → Font | [`Font/selector.sh`](../aspire/aspire-menu/actions/Style/Font/selector.sh) | Elige una familia de fuentes con `dmenu`. |
| Style → Menu Bar | [`Style/MenuBar/selector.sh`](../aspire/aspire-menu/actions/Style/MenuBar/selector.sh) | Presenta los temas de Waybar en una lista `dmenu`; detalles en [09-aspire-tools.md](09-aspire-tools.md). |

`launcher_activo` contiene actualmente `style1`; `powermenu_activo`
contiene `style3`. El lanzador traduce el primer valor a
`launchers/style1.rasi`. Los dos powermenus buscan
`powermenu/style3.rasi`. Los scripts aceptan también los formatos antiguos
`type1/style1`, `type-1/style-1`, `style-1` y `style1`, y se quedan con el
número de estilo.

La opción Lock de ambos powermenus llama a
[`System/lock.sh`](../aspire/aspire-menu/actions/System/lock.sh), igual que
System → Lock en Aspire Menu. El script lee el fondo activo de Aspire BG y
lo muestra con `swaylock`; no depende de Waypaper. Al desbloquear, swaylock
termina y libera sus recursos.

## Organización de `~/.config/rofi/`

| Ruta | Contenido |
|---|---|
| `config.rasi` | Modos, opciones generales y tema por defecto de Rofi. |
| `fonts/font.rasi` | Fuente común de todos los temas; la genera Style → Font. |
| `font.rasi` | Enlace de compatibilidad a `fonts/font.rasi` para configuraciones antiguas. |
| `launcher_activo` | Estilo elegido para el lanzador. |
| `powermenu_activo` | Estilo elegido para el powermenu. |
| `launchers/style1.rasi` … `style16.rasi` | Dieciséis estilos del lanzador. |
| `launchers/selector/` | Tema para las listas `dmenu` de selectores. Incluye `shared/`. |
| `launchers/retro-simple/` | Tema compacto que usa el selector de temas Waybar. |
| `powermenu/style1.rasi` … `style5.rasi` | Cinco estilos del powermenu; comparten `shared/`. |
| `applets/` | Estilos `style1.rasi` … `style15.rasi`, fuente/colores en `shared/` y el puntero de estilo activo en `shared/theme.bash`. |
| `extra/battery-limit/` | Tema del selector del límite de carga de la batería. |
| `extra/clipboard/` | Tema del selector alternativo del portapapeles; el flujo actual de Aspire Menu usa `actions/Utils/clipboard.sh`. |
| `colors/` | Paletas generadas por el theme-engine o por matugen. |

Los nombres son una sola dimensión: `styleN.rasi` en launchers, applets y
powermenu. Así el valor guardado en `launcher_activo` o `powermenu_activo`
coincide directamente con la ruta del tema. Los applets conservan las quince
variantes; `applets/shared/theme.bash` indica cuál está activa.

La lógica de los menús vive en `~/.dots/scripts/rofi/`: `powermenu.sh`,
`applets/` (applets y `battery-limit.sh`) y `power-profiles/` (perfiles de
energía, con su `style-1.rasi` en la misma carpeta). `~/.config/rofi/`
conserva solo los temas `.rasi`, las paletas y los marcadores de estilo
activo.

## Temas `.rasi` y paleta

Los temas `.rasi` controlan la disposición, dimensiones, tipografía, colores
y estados de selección de la ventana. `config.rasi` define los valores
generales y el tema por defecto (`gruvbox-dark`); los scripts pueden
sobrescribirlo al pasar `-theme`.

El tema activo del lanzador,
[`style1.rasi`](../../.config/rofi/launchers/style1.rasi),
importa `~/.config/theme-engine/current/colors.rasi` y
`~/.config/rofi/fonts/font.rasi`. Los temas de selector, applets y powermenu
importan sus archivos `shared/colors.rasi` y `shared/fonts.rasi`; ambos
apuntan a la paleta activa y a la fuente común.

Todos los temas de `launchers/`, `applets/`, `powermenu/` y
`extra/battery-limit/` usan la paleta de `~/.config/theme-engine/current/`
y la fuente de `fonts/font.rasi`. El selector del límite de carga
([`extra/battery-limit/style.rasi`](../../.config/rofi/extra/battery-limit/style.rasi))
es el que abre Aspire Menu → Tools → Límite de carga y Aspire Tools.

## Menú de perfiles de energía (Super+P)

El clic del módulo `battery#bat1` y `SUPER+p` abren el mismo menú Rofi:
`~/.dots/scripts/rofi/power-profiles/power-profiles.sh`. Está basado en un
estilo de applets de [`adi1090x/rofi`](https://github.com/adi1090x/rofi)
y adaptado (colores del theme-engine, fuente activa y esquinas cuadradas).

- Prompt con icono de **nivel de batería** (`󰁺`…`󰂂`), que pasa a `󰂄` al
  cargar y a `󰂅` cuando está llena, con etiqueta `PROFILE`. El perfil activo
  no se repite en texto: Rofi resalta la fila activa con `-a` (sin caracteres
  añadidos a las opciones).
- El texto inferior muestra el **consumo en vatios y el nivel actual**
  (`Consumo X W · BAT N%`), leído de `/sys/class/power_supply/BAT*`
  (`power_now` o `current_now × voltage_now`).
- Opciones: `󰌪 power-saver`, `󰑲 balanced`, `󰑣 performance`; solo la activa
  lleva un punto `•` delante y el cursor arranca en esa fila. Se aplica con
  `powerprofilesctl set` y confirma con notificación de mako.
- El menú tiene 320 px de ancho y **altura automática** (`listview { lines: 3 }`),
  para que se vean las tres opciones sin dejar espacio de más.
- Sustituye al selector anterior de la TUI `aspire-battery` y al applet de
  batería, que se eliminaron.

## Estado heredado e incidencias conocidas

- El antiguo menú `SUPER+s` y `scripts/rofi_menu_selector.sh` se eliminaron;
  ese atajo ya no existe. El selector de estilos vigente es
  Aspire Menu → Style.
- `menu.toml` declara acciones `launcher_apply` y `powermenu_apply`, pero
  sus destinos `Style/Launcher/apply.sh` y `Style/Powermenu/apply.sh` no
  existen actualmente. Los selectores sí escriben los marcadores de estilo.
- `extra/clipboard/` conserva solo el tema; su selector propio se eliminó
  porque Aspire Menu ya trae `Utils/clipboard.sh`. En `applets/`, solo el menú de perfiles
  está conectado (a `SUPER+p` y al clic de Waybar); el resto no tiene atajo.

El diseño del antiguo menú jerárquico se conserva en
`extra/menu-design.rasi` como referencia reutilizable para otros menús;
el menú actual es Aspire Menu.
