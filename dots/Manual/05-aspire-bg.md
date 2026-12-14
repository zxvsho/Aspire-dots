# Aspire BG: selector de fondos y temas

Aspire BG es el selector de fondos de pantalla del entorno Aspire. Permite
aplicar imágenes o vídeos, mantener asignaciones distintas por monitor y explorar
los fondos en cuatro vistas. También puede crear o aplicar esquemas Tinty y
reaplicar la paleta activa. El componente de interfaz usa Relm4 0.11 sobre
GTK4 y layer-shell para Wayland.

## Abrir la aplicación

Ejecuta `aspire-bg` o ábrelo desde Aspire Menu. La aplicación conserva su
configuración entre ejecuciones y, al aplicar un fondo, permanece abierta en la
cuadrícula local.

Aspire BG trabaja con archivos locales. En **Options → Folder**, Zenity abre
el selector centrado y flotante en Mango. El selector muestra una muestra de
la carpeta; puedes ordenarla o actualizarla desde la barra.

## Modo local

La selección muestra hasta 40 fondos de la carpeta configurada. Acepta
imágenes PNG, JPEG, WebP, BMP y GIF, además de vídeos MP4,
M4V, WebM, MKV, MOV, AVI y OGV. La vista previa se carga en segundo plano y se
guarda en `~/.cache/aspire-bg/`.

Haz clic en una miniatura para aplicar el fondo. También puedes enfocar una
miniatura con el teclado y pulsar **Enter**. Después de aplicarlo, Aspire BG
envía una notificación de escritorio. La paleta permanece sin cambios.

La barra contiene:

- **View**: recorre **Grid** (tres columnas), **Compact** (cinco columnas),
  **Focus** (un fondo grande sin recortar) y **Carousel** (el fondo y sus
  vecinos). La última vista se guarda en `preview_mode`.
- **Refresh**: vuelve a leer la carpeta y genera otra selección cuando el
  orden es aleatorio.
- **Random**: aplica al instante un elemento aleatorio de la selección visible.
- **Options**: abre los ajustes.

En **Options** se encuentran:

- **Wallpaper engine**: backend local detectado en el sistema.
- **Monitor**: `All` o una salida conectada.
- **Fit**: `fill`, `stretch`, `fit`, `center` o `tile`.
- **Sort by**: `Random`, `Last modified`, `Date added` o `Oldest first`.
- **Subfolders**: incluye subdirectorios.
- **Hidden files**: incluye entradas ocultas.
- **Folder**: abre el selector en la carpeta actual.
- **Exit**: cierra la aplicación.

La carpeta, el backend, los ajustes, el orden y las opciones de exploración se
guardan en `~/.config/aspire-bg/config.ini`.

### Orden y actualización

La selección aleatoria usa muestreo de la carpeta y muestra como máximo 40
elementos. Los otros órdenes muestran hasta 40 archivos según su fecha de
modificación o creación. Fuera del carrusel, **Refresh** da prioridad a los fondos que no estaban
en la selección anterior y aplica el orden elegido dentro de cada grupo. Si no hay suficientes fondos nuevos,
rellena las plazas con fondos de la selección anterior. **Random** aplica uno
de los elementos que ya están visibles.

## Monitores y motores de fondo

La lista de backends se construye comprobando qué ejecutables están disponibles
en `PATH`. Aspire BG reconoce:

` swaybg`, `swww`, `awww`, `wallutils`, `hyprpaper`, `mpvpaper`, `gslapper`,
`xwallpaper`, `feh` y `linux-wallpaperengine`.

`wallutils` se detecta mediante `setwallpaper`, y `hyprpaper` mediante
`hyprctl`. Si no hay un backend disponible, la cuadrícula indica que se debe
instalar uno.

La opción **Monitor** determina el destino del siguiente fondo que apliques.
Con `All`, el fondo se aplica a todas las salidas y se eliminan las
asignaciones independientes guardadas. Si eliges una salida concreta, Aspire
BG actualiza esa salida y conserva las asignaciones de las demás. La
posibilidad de mostrar fondos distintos depende del backend: `wallutils`,
`linux-wallpaperengine`, `feh` y `xwallpaper` no admiten asignaciones distintas
por salida en esta implementación y mostrarán un error si se solicitan.

Para fondos en movimiento se necesita `mpvpaper` o `gslapper`. Tener instalado
`mpv` por sí solo no añade un backend de fondos animados. La vista previa de
vídeos utiliza `ffmpeg`; si no está disponible, los fondos de vídeo pueden no
tener miniatura animada. La reproducción de la miniatura se limita al vídeo
seleccionado.

## Carrusel

**Carousel** muestra una imagen principal centrada y hasta cuatro imágenes
vecinas. La ventana se expande a la pantalla para centrar esta vista. La
selección actual puede cambiarse con las flechas o la rueda del ratón. En
esta vista la barra de controles permanece oculta.

- Haz clic en la imagen central para aplicar el fondo seleccionado.
- Haz clic en una imagen lateral para seleccionarla y aplicarla.
- `Ctrl+D` vuelve a cargar la selección del carrusel.
- `Ctrl+S` avanza a la siguiente vista local.

Al aplicar un fondo desde el carrusel, Aspire BG se cierra y recuerda esa vista.

## Teclado

| Teclas | Acción |
|---|---|
| Flechas | Mover el foco por la selección |
| `Enter` | Aplicar el fondo enfocado en el modo local |
| `Ctrl+R` | Actualizar la selección local |
| `Ctrl+S` | Recorrer Grid, Compact, Focus y Carousel |
| `Ctrl+D` | Actualizar la selección del carrusel |
| `Ctrl+Z` | Ocultar o mostrar la barra fuera del carrusel |
| `Esc` | Cerrar Aspire BG |

Las flechas funcionan aunque el puntero no esté encima de una miniatura.
`Ctrl+D` actualiza la selección en carrusel.

## Paleta de colores

Los comandos de Aspire BG para esquemas Tinty incluyen:

```sh
aspire-bg --set-tinty-theme NOMBRE
aspire-bg --create-tinty-theme base16
aspire-bg --create-tinty-theme base24
aspire-bg --generate-tinty-theme IMAGEN --theme-system base16
aspire-bg --apply-colors
```

## Configuración, caché y compatibilidad

- Configuración: `~/.config/aspire-bg/config.ini`.
- Se puede usar otra ubicación del INI definiendo `ASPIRE_BG_CONFIG`.
- Caché de miniaturas: `~/.cache/aspire-bg/`.
- Si no existe el INI de Aspire BG pero sí el de Waypaper, se importa una vez
  la configuración anterior. El antiguo `post_command` que ejecutaba
  `cambio_color.sh` se vacía durante esa migración; la gestión de colores
  corresponde a Aspire BG y `aspire-core`.

Los errores de aplicación se informan con una notificación de escritorio y
por `stderr`. La notificación de éxito depende de `notify-send`; para verla,
el sistema debe tener un servicio de notificaciones, como Mako.

## CLI

```text
aspire-bg
aspire-bg --restore
aspire-bg --random
aspire-bg --next
aspire-bg --wallpaper IMAGEN
aspire-bg --apply-colors
aspire-bg --set-tinty-theme NOMBRE
aspire-bg --create-tinty-theme [base16|base24]
aspire-bg --generate-tinty-theme IMAGEN [--theme-system base16|base24]
aspire-bg --folder DIRECTORIO
aspire-bg --backend NOMBRE
aspire-bg --monitor NOMBRE|All
aspire-bg --fill fill|stretch|fit|center|tile
aspire-bg --zen-mode
aspire-bg --list
aspire-bg --status
aspire-bg --no-colors
aspire-bg --no-post-command
aspire-bg --help
aspire-bg --version
```

- `--restore` reaplica el fondo guardado sin volver a generar los colores.
- `--random`, `--next` y `--wallpaper` aplican un fondo desde la terminal.
- `--apply-colors` vuelve a aplicar el motor de color activo.
- `--folder`, `--backend`, `--monitor` y `--fill` permiten indicar opciones
  para la operación o ejecución. Los cambios hechos desde la interfaz se
  guardan en el INI.
- `--list` imprime JSON con el backend, monitor, fondo actual y archivos
  encontrados.
- `--no-colors` omite el cambio de paleta al aplicar un fondo.
- `--no-post-command` omite un `post_command` heredado si aún está configurado.
- `--zen-mode` inicia el modo local con la barra oculta.

## Diagnóstico rápido

| Problema | Qué comprobar |
|---|---|
| No aparece un backend | Instala su ejecutable y vuelve a abrir Options; la lista se detecta en `PATH`. |
| `mpv` está instalado pero no aparece | Para fondos de vídeo se necesita `mpvpaper` (o `gslapper`), no solo `mpv`. |
| No hay miniatura de vídeo | Comprueba que `ffmpeg` esté instalado y que el formato se pueda decodificar. |
| Folder no abre | Comprueba que `aspire-files` esté instalado y accesible por `PATH`. |
| No se aplican fondos distintos por monitor | Usa un backend con aplicación por salida; `wallutils`, `linux-wallpaperengine`, `feh` y `xwallpaper` no lo permiten aquí. |
| No se ve la notificación de éxito | Comprueba `notify-send` y el servicio de notificaciones, por ejemplo Mako. |
| Quiero cambiar los colores | Usa `aspire-bg --set-tinty-theme NOMBRE` o `aspire-bg --apply-colors`. |

Para las opciones exactas de desarrollo, las dependencias y el flujo interno,
consulta el [README de Aspire BG](../aspire/aspire-bg/README.md).
