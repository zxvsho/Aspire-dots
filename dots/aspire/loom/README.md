# LOOM

Editor de paletas para los dotfiles Aspire en Arch Linux con MangoWM. La
interfaz usa Rust y Slint. La distribución toma como referencia Aether: imagen
en el centro, controles de extracción a la izquierda e inspector a la derecha.

Consulta el [manual de usuario](../../Manual/loom.md) y la
[guía de desarrollo](DESARROLLO.md).

## Abrir la GUI

Busca **LOOM** en el lanzador de aplicaciones de MangoWM (`Alt+Espacio`).
También puedes iniciarlo con `loom-gui`. Para compilar e instalar en tu cuenta:

```sh
cd ~/.dots/aspire/loom
cargo build --release --locked -p loom-cli -p loom-gui --bin loom --bin loom-gui
bash scripts/install.sh
```

El instalador copia los binarios en `~/.local/bin` y registra `loom.desktop`
y el icono en el directorio de datos XDG. El lanzador añade `~/.local/bin` a
la ruta de LOOM y Aspire aunque Mango no lo tenga en su `PATH`. La regla `^loom$` en
`~/.config/mango/rule.toml` desactiva desenfoque y fundidos y fija la opacidad
al 100 % con y sin foco. Cierra una ventana existente de Loom antes de abrir
la versión nueva desde el lanzador.

**Local** lee la carpeta de fondos de Aspire BG, salvo que se configure otra
en LOOM. `Ctrl+O` abre Local; al pulsar una miniatura se abre una vista previa
grande antes de enviarla al editor. **Abrir archivo…** usa el selector GTK de
Zenity para elegir un archivo directamente. La carpeta se guarda en las preferencias. La
vista previa conserva hasta 2048 px en el lado mayor; la extracción y la
aplicación de fondos usan el original. Wallhaven muestra 24 resultados
por página y carga sus miniaturas en paralelo.

## Crear un tema

1. Abre una imagen desde el editor o selecciona un fondo en **Local**.
2. El modo predeterminado es **Oscuro** y el estilo es **Suave**, que conserva
   los matices de la imagen y reduce la saturación. También puedes elegir claro o automático,
   además del algoritmo y el estilo. Pulsa
   **Extraer** (`Ctrl+E`) para obtener una paleta editable. Al cambiar de estilo,
   LOOM reutiliza el análisis de la imagen.
3. Pulsa un color para abrir su inspector: admite
   hexadecimal, canales RGB/HSL/OKLCH, armonías y tonos. A la izquierda están
   los ajustes globales. `Ctrl+Z` y `Ctrl+Y` deshacen y rehacen cambios.
4. Escribe un nombre y pulsa **Guardar** (`Ctrl+S`). Se crea un YAML en
   `$XDG_DATA_HOME/loom/themes` (por defecto `~/.local/share/loom/themes`).
   Si el nombre ya existe, el editor pide otro en vez de sobrescribirlo.

La paleta de la GUI tiene **24 roles Base24** (`base00`–`base17`). El editor puede
abrir un esquema Base16 y completar los ocho roles adicionales en una copia.
Extraer, editar y guardar funciona sin el binario `tinty`. Guardar no aplica
la paleta al escritorio.

## Aplicar, personalizar y restaurar

- **Aplicar paleta** (`Ctrl+Enter`) publica los colores y los bordes mediante
  Aspire. El menú de la derecha permite aplicar el tema junto con la imagen
  abierta, cambiar solo el fondo, cambiar solo los bordes, restaurar el
  tema anterior del historial de LOOM o exportar la candidata a YAML.
- **Live** activa la publicación automática de la paleta después de una pausa
  de 750 ms al editar. Se inicia apagado. Apagarlo conserva la última
  publicación; para regresar a un tema registrado utiliza **Restaurar tema
  anterior**. Los cambios de Live no generan una entrada por edición.
- **Destinos y colores** muestra las conexiones compartidas de `aspire-core`
  y registra nuevos destinos mediante `.tpl`. Puedes elegir cualquier muestra
  Base24 para el foco y el borde de MangoWM, la selección o el texto. **Plantillas**
  modifica un rol ANSI (`color0`–`color15`) de una salida de Aspire: elige un
  archivo, un rol y pulsa **Usar muestra seleccionada**. **Restaurar** vuelve al
  color heredado. Ambos ajustes se usan en la próxima publicación.
- La aplicación de fondo usa el backend y monitor que tengas configurados en
  `aspire-bg`. El historial de una aplicación conjunta guarda la imagen y el
  fondo anterior conocido por Aspire. La restauración requiere que el archivo
  correspondiente siga disponible.

## Colores del dotfile

Al aplicar una paleta, `aspire-core` actualiza el tema de Favnyr y selecciona
la variante que conserva el fondo y el texto de esa paleta. LOOM usa la misma
variante. Editar una candidata solo cambia el editor hasta publicar la paleta.

## Estado de las vistas

| Vista | Funciones actuales |
|---|---|
| Editor | Vista previa, extracción Base24, edición por canal y hex, ajustes, guardado y aplicación de paleta. |
| Local | 28 miniaturas por página, filtro por nombre, orden y apertura en el editor. |
| Temas | Catálogo local de temas propios y de Tinty, con filtros separados por origen y variante. Importa YAML y abre esquemas en el editor. |
| Wallhaven | API pública sin cuenta. Búsqueda SFW, categorías, orden, resolución mínima, 28 miniaturas por página y cuadrícula adaptable S/M/L. Pulsa una tarjeta para abrir el original. |
| Favoritos | Abre temas y fondos guardados y quítalos de la lista. Para añadir un fondo, abre su imagen y pulsa la estrella junto a **Abrir…**. |

`SPEC-LOOM.md` conserva el diseño de referencia. La GUI no replica todas las
herramientas de Aether: edición de imágenes, selección y arrastre múltiple de
muestras y edición del código fuente de las plantillas. El CLI conserva las
operaciones de renombrar y borrar temas propios.

```sh
loom --help
loom targets list
loom color templates
loom apply --only bordes --dry-run
loom apply --wallpaper /ruta/a/imagen.jpg --dry-run
```

## Validación

El renderizador de Slint 1.14 podía dejar de refrescar en Wayland tras un
redibujado sin cambios. Loom usa Slint 1.15.1, que incluye la
[corrección de Winit](https://github.com/slint-ui/slint/commit/5c21a835f71d).
La GUI agrupa actualizaciones pendientes, limita el trabajo obsoleto y carga
las imágenes fuera del hilo de la ventana.

El recorrido **Local → vista previa → extracción → inspector → guardar →
reabrir desde Temas** se probó con clics en MangoWM/Wayland y un `HOME`
temporal, sin Tinty ni FFmpeg en `PATH`. El YAML resultante contiene los
24 roles. También se probaron los favoritos, la edición RGB con Live, los
destinos, la vista previa al reducir la ventana de 1672×992 a 746×992 y al
maximizar, y la opacidad con y sin foco. En Wallhaven se comprobó una segunda
página de resultados y la apertura del original descargado en el editor.
Una prueba continua de 300 s completó 123 recorridos **Local → imagen →
Editor** con eventos de puntero Wayland y confirmación visual en cada paso.

Con Aspire aislado se verificó publicar paleta, fondo y bordes, volver a la
aplicación anterior y restaurar el estado si falla una plantilla o un editor.
En una sesión aislada de MangoWM se eligió una muestra Base24 en **Destinos y
colores**, se guardó para el foco y se comprobó el valor en Mango. Los colores
de fondo y barra de LOOM coincidieron con la variante clara del tema de Favnyr
mientras la extracción arrancaba en Oscuro.
La suite incluye pruebas de paginación de 28 imágenes, separación del
catálogo, destinos propios y publicación de los overrides de escritorio.
LOOM pasa 95 pruebas; una medición manual está marcada como ignorada.
