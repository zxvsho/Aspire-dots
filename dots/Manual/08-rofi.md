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

El modo de script `menu:<script>` que aún aparece en
[`selector_menu/rofi-menu.rasi`](../../.config/rofi/launchers/selector_menu/rofi-menu.rasi)
pertenece al menú jerárquico antiguo. El menú global actual es Aspire Menu;
ese modo y [`rofi-menu.sh`](../scripts/rofi-menu.sh) se conservan como
restos, pero no están conectados a los atajos activos.

## Atajos y flujos actuales

Los atajos se definen en
[`bind.toml`](../../.config/mango/bind.toml):

| Atajo | Acción |
|---|---|
| `SUPER+space` | Abre el lanzador `drun` con el tema guardado en `launcher_activo`. |
| `ALT+space` | Abre Aspire Menu; no es el lanzador Rofi. |
| `SUPER+x` | Ejecuta el powermenu Rofi heredado. |
| `SUPER+p` | Abre el menú Rofi de perfiles de energía (`assets/rofi/applets/power/`), el mismo que el clic del módulo de batería. |
| `SUPER+ALT+b` | Abre con Rofi el selector de temas de Waybar. |
| `SUPER+s` | Todavía apunta al selector heredado incompleto; ver incidencias abajo. |

Desde Aspire Menu también se usan estas acciones:

| Acción | Script | Función |
|---|---|---|
| Lanzador de aplicaciones | [`Apps/launcher.sh`](../aspire/aspire-menu/actions/Apps/launcher.sh) | Lee `launcher_activo` y ejecuta `rofi -show drun` con el `.rasi` elegido. |
| Sistema → Powermenu | [`System/powermenu.sh`](../aspire/aspire-menu/actions/System/powermenu.sh) | Presenta las acciones de energía con `rofi -dmenu` y el tema activo del powermenu. |
| Utilidades → Portapapeles | [`Utils/clipboard.sh`](../aspire/aspire-menu/actions/Utils/clipboard.sh) | Muestra `cliphist list` con `rofi -dmenu`; copia la selección con `wl-copy`. |
| Style → Launcher | [`Style/Launcher/selector.sh`](../aspire/aspire-menu/actions/Style/Launcher/selector.sh) | Elige entre cuatro tipos y cuatro estilos, y escribe `launcher_activo`. |
| Style → Powermenu | [`Style/Powermenu/selector.sh`](../aspire/aspire-menu/actions/Style/Powermenu/selector.sh) | Elige uno de cinco estilos y escribe `powermenu_activo`. |
| Style → Engine | [`Engine/selector.sh`](../aspire/aspire-menu/actions/Style/Engine/selector.sh) | Elige el motor de color con `dmenu`. |
| Style → Theme | [`Theme/selector.sh`](../aspire/aspire-menu/actions/Style/Theme/selector.sh) | Elige un tema de Tinty con `dmenu`. |
| Style → Font | [`Font/selector.sh`](../aspire/aspire-menu/actions/Style/Font/selector.sh) | Elige una familia de fuentes con `dmenu`. |
| Style → Menu Bar | [`Style/MenuBar/selector.sh`](../aspire/aspire-menu/actions/Style/MenuBar/selector.sh) | Presenta los temas de Waybar en una lista `dmenu`; detalles en [09-aspire-tools.md](09-aspire-tools.md). |

`launcher_activo` contiene actualmente `type1/style1`; `powermenu_activo`
contiene `style3`. El lanzador traduce el primer valor a
`launchers/type1/style1.rasi`. Los dos powermenus buscan
`powermenu/type1/style3/style.rasi`.

La opción Lock de ambos powermenus llama a
[`System/lock.sh`](../aspire/aspire-menu/actions/System/lock.sh), igual que
System → Lock en Aspire Menu. El script lee el fondo activo de Aspire BG y
lo muestra con `swaylock`; no depende de Waypaper. Al desbloquear, swaylock
termina y libera sus recursos.

## Organización de `~/.config/rofi/`

| Ruta | Contenido |
|---|---|
| `config.rasi` | Modos, opciones generales y tema por defecto de Rofi. |
| `font.rasi` | Regla de fuente consumida por algunos temas. |
| `launcher_activo` | Tipo y estilo elegidos para el lanzador. |
| `powermenu_activo` | Estilo elegido para el powermenu. |
| `launchers/type1` … `type4` | Cuatro archivos `.rasi` por tipo de lanzador. |
| `launchers/selector_menu` | Tema para las listas `dmenu` de selectores. Incluye `shared/` y un tema antiguo para `rofi-menu.sh`. |
| `launchers/retro-simple` | Tema compacto que usa el selector de temas Waybar. |
| `powermenu/type1/style1` … `style5` | Temas del powermenu; cada estilo tiene `style.rasi` y archivos compartidos. |
| `applets/` | Scripts propios en `~/.dots/assets/rofi/applets/`: `battery/` (`SUPER+p`) y `power/` (clic de Waybar y opción *Power profile* del applet). |
| `extra/clipboard/` | Selector y vista previa alternativos del portapapeles; el flujo actual de Aspire Menu usa `actions/Utils/clipboard.sh`. |

## Temas `.rasi` y paleta

Los temas `.rasi` controlan la disposición, dimensiones, tipografía, colores
y estados de selección de la ventana. `config.rasi` define los valores
generales y el tema por defecto (`gruvbox-dark`); los scripts pueden
sobrescribirlo al pasar `-theme`.

El tema activo del lanzador,
[`type3/style3.rasi`](../../.config/rofi/launchers/type3/style3.rasi),
importa `~/.config/theme-engine/current/colors.rasi` y
`~/.config/rofi/font.rasi`. Los temas de selector y powermenu importan sus
archivos `shared/colors.rasi` y `shared/fonts.rasi`.

Los archivos compartidos del selector, `launchers/retro-simple/style.rasi` y
los estilos de powermenu apuntan a
`~/.config/rofi/colors/matugen-wallpaper.rasi`. Ese archivo **sí está
presente**: theme-engine lo recrea como enlace simbólico a
`~/.config/theme-engine/colors.rasi` al aplicar un tema. El menú de perfiles
no depende de esa ruta heredada: importa directamente
`~/.config/theme-engine/current/colors.rasi`.

## Menú de perfiles de energía (Super+P)

El clic del módulo `battery#bat1` y `SUPER+p` abren el mismo menú Rofi:
`~/.dots/assets/rofi/applets/power/power-profiles.sh`. Estilo:
`applets/type-1/style-2.rasi` de [`adi1090x/rofi`](https://github.com/adi1090x/rofi)
adaptado (colores del theme-engine, fuente activa y esquinas cuadradas).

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

- `SUPER+s` ejecuta `scripts/rofi_menu_selector.sh`, que intenta llamar a
  `scripts/rofi_style_selector.sh`; ese archivo no existe. No es el selector
  de estilos vigente: usa Aspire Menu → Style.
- Los selectores de Launcher, Powermenu, Theme, Engine y Font también
  intentan invocar un `rofi_style_selector.sh` inexistente al cancelar.
- `menu.toml` declara acciones `launcher_apply` y `powermenu_apply`, pero
  sus destinos `Style/Launcher/apply.sh` y `Style/Powermenu/apply.sh` no
  existen actualmente. Los selectores sí escriben los marcadores de estilo.
- `extra/clipboard/` sigue en disco, pero no está enlazado desde los atajos
  ni desde el flujo activo del menú. En `applets/`, solo el menú de perfiles
  está conectado (a `SUPER+p` y al clic de Waybar); el resto no tiene atajo.

No usar `rofi-menu.sh` ni `rofi-menu.rasi` como referencia para el menú
actual: Aspire Menu reemplazó esa interfaz jerárquica.
