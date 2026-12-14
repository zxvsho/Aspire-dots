# LOOM: editor de temas Base24

LOOM convierte imágenes en paletas Base24 y publica colores para el escritorio de Aspire. Se abre desde **Alt+Espacio → LOOM** o con `loom-gui`. No necesitas Tinty para extraer, editar, guardar ni aplicar una paleta propia. Tinty aporta un catálogo adicional si está instalado y tiene esquemas descargados.

## Recorrido rápido

1. Abre **Local** con **Ctrl+O**. Pulsa una miniatura para verla en grande, y después **Abrir en el editor** (`Enter`). **Abrir archivo…** abre el selector GTK de Zenity para una ruta puntual. Local muestra hasta **28 imágenes por página** y Wallhaven hasta **24**, con su paginador encima de la cuadrícula.
2. En el **Editor**, usa **Ajustes** para ocultar o mostrar la barra izquierda. La imagen completa se ve por defecto, con una vista previa de hasta 1600 px en el lado mayor. **Llenar** ocupa todo el marco y puede recortar la imagen; **Ajustar** vuelve a mostrarla completa. La extracción y el fondo usan el archivo original.
3. Pulsa **Extraer** (`Ctrl+E`). LOOM arranca en **Auto** con el estilo **Fiel**: elige un fondo claro u oscuro según la imagen, conserva sus matices y usa un tono representativo como acento. Ajusta la luminosidad para que el texto se lea. Debajo de la vista previa están la paleta Base24 y sus 24 colores editables. `Ctrl+Z` y `Ctrl+Y` deshacen y rehacen cambios.
   - En **Ajustes**, despliega **Cuantización** o **Extracción** y abre los grupos **Estilo**, **Teoría del color**, **Ambiente** y **Práctico**. **Presets** muestra paletas con una franja de muestras; al elegir una, LOOM conserva la imagen abierta.
   - **Paleta Base24** muestra los nombres de rol encima de las 24 muestras. Al elegir otro estilo, LOOM genera una nueva paleta reutilizando el análisis de la imagen.
4. Escribe un nombre y pulsa **Guardar** (`Ctrl+S`). Guarda un YAML en `$XDG_DATA_HOME/loom/themes` (por defecto `~/.local/share/loom/themes`) sin reemplazar archivos existentes. El menú junto a **Aplicar paleta** permite exportar la candidata a otro directorio.

## Galerías y catálogo

- **Wallhaven**: escribe una consulta en la barra superior y pulsa **Buscar** o `Enter`. Permite filtrar por categoría y resolución mínima, cambiar orden y elegir un tamaño de cuadrícula S/M/L. La búsqueda pública es SFW. Seleccionar una tarjeta descarga el original y lo abre en el editor.
- **Local**: busca por nombre, cambia el orden o elige otra carpeta. LOOM recuerda la carpeta seleccionada al volver a abrirlo. En MangoWM, los selectores de archivos y carpetas se abren flotantes y centrados.
- **Temas**: el catálogo local reúne los esquemas instalados de **Tinty** y **Mis temas** (los que guardaste o importaste). Usa los filtros de origen y variante por separado. Abrir un tema lo carga en el editor; guardar una edición crea otro archivo. Los esquemas Base16 pueden abrirse y completarse como Base24.
- **Favoritos**: pulsa la estrella en una tarjeta de tema o en la barra de la imagen abierta. Desde Favoritos puedes abrir o quitar entradas; quitar un favorito no borra el archivo original.
- **Acerca**: muestra la versión de LOOM y la ubicación de los manuales.

## Colores del escritorio

Abre **Colores del escritorio** en la barra de Aspire.

- Elige el borde **enfocado** o **normal** de MangoWM, u otro rol. Usa una muestra de **Paleta del editor**, un **Color editado** o escribe un valor `#RRGGBB`. **Fijar color** aplica el valor y lo conserva en futuros cambios de tema. **Heredar** quita el color fijo; úsalo si quieres que ese rol vuelva a seguir los colores de la imagen.
- Las integraciones disponibles se habilitan por defecto. Las terminales se actualizan si existe su configuración; algunas necesitan que su configuración principal importe el archivo generado.
- **+ Añadir .tpl** registra un destino propio en `aspire-core`. Crea, por ejemplo, `mi-app.css.tpl` con `:root { --fondo: ${bg}; --texto: ${fg}; --foco: ${focus}; }` e impórtalo. Después de aplicar una paleta, configura la app para que lea `~/.config/theme-engine/current/mi-app.css`. Puedes activar y desactivar el destino desde la lista.
- **Plantillas** en la barra inferior establece un override ANSI `color0` a `color15` para una salida concreta.

## Aplicar y restaurar

**Usar de fondo**, en la cabecera del editor, envía la imagen abierta a Aspire BG. **Aplicar paleta** (`Ctrl+Enter`) publica colores y bordes. Su menú incluye **paleta + bordes + fondo**, **solo bordes** y **restaurar tema anterior**. Para restaurar el fondo debe seguir existiendo el archivo correspondiente.

**Live** empieza apagado. Al activarlo, LOOM publica la paleta tras una pausa al editar. Desactivarlo conserva la última publicación. Guardar un YAML nunca aplica cambios por sí solo.

```sh
loom --help
loom targets list
loom targets add ~/mi-app.css.tpl
loom targets set mi-app.css off
loom color reset focus
loom apply --only bordes --dry-run
```

El [README del proyecto](../aspire/loom/README.md) recoge el estado de implementación. La [guía de desarrollo](../aspire/loom/DESARROLLO.md) explica cómo modificarlo.
