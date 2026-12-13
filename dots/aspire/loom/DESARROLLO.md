# LOOM: guía para mantener y modificar la aplicación

Usa este archivo como punto de entrada si vas a cambiar LOOM, a mano o con una IA. El manual de usuario actual es [`../../Manual/loom.md`](../../Manual/loom.md). `SPEC-LOOM.md` es el diseño de referencia histórico: si difiere del código o del manual, comprueba la implementación antes de dar una función por hecha.

## Mapa del código

| Ubicación | Responsabilidad |
|---|---|
| `loom-gui/src/main.rs` | Arranque de Slint, identidad Wayland `loom`, callbacks y conexiones al coordinador. |
| `loom-gui/src/app.rs` | `Action` → coordinador → `Work` → resultado → `Snapshot`. Carga, búsqueda, galería, edición, historial de edición, Live y preferencias. |
| `loom-gui/ui/main.slint` | Navegación, distribución central, inspector, barras inferiores y menús. `ui/views/` contiene Editor, Wallhaven, Local, Temas, Favoritos, Destinos y Acerca. |
| `loom-gui/ui/components.slint` | Controles compartidos, tarjetas y paginador; conserva el aspecto del resto de la GUI. |
| `loom-gui/src/thumbnail.rs`, `catalog.rs`, `theme.rs` | Búferes de imagen, índices locales/Tinty y colores de la interfaz leídos de Aspire. |
| `loom-core/src/` | Base24, extracción/ajustes, color, YAML, archivos y favoritos. `wallhaven.rs` habla con la API y `apply.rs` publica mediante Aspire. |
| `loom-cli/src/` | Entrada de terminal y comandos; reutiliza `loom-core`. |
| `../core/src/theme_engine.rs`, `color_settings.rs`, `mango_config.rs` | Publicación compartida con Aspire, generación y transacción de plantillas, preferencias e integración de bordes con MangoWM. |
| `assets/`, `scripts/install.sh` | Iconos, registro XDG `loom.desktop` e instalación local. |

## Invariantes que conviene preservar

- La GUI no hace E/S, solicitudes de red ni extracción en callbacks Slint. El coordinador y los trabajadores realizan esa labor. Solo hay un snapshot despachado al hilo gráfico y se conserva el más reciente pendiente. Mantén los identificadores de trabajos para descartar resultados obsoletos.
- El catálogo **Temas** combina `Store::list_themes()` con `Tinty::list_all()`. Los filtros de origen y variante son independientes. **Local** enumera 28 imágenes por página y **Temas** muestra 12 esquemas por página.
- La galería de Wallhaven toma una página de 24 resultados por solicitud y conserva la semilla de orden aleatorio. El grupo de miniaturas y la descarga del original tienen trabajadores separados de la consulta de páginas. Descarta resultados de miniaturas de páginas anteriores.
- La paleta editada tiene 24 roles. La GUI usa `Mode::Auto` y `Style::Faithful` al arrancar. Al publicar, Aspire selecciona en Favnyr la variante cuyo fondo corresponde a la paleta aplicada. LOOM observa la paleta de Aspire con `aspire_graph::theme_watch` y la recarga mediante `aspire_core::colors::load_theme_colors()`.
- La vista previa usa hasta 2048 px en el lado mayor y un escalado SIMD con Lanczos3. El original se conserva para extraer y aplicar. **Ajustar** usa `contain`; **Llenar** usa `cover`. La carpeta elegida en Local se guarda en `wallpaper_folder`. Los selectores nativos de Zenity llevan el prefijo `LOOM —` para la regla de MangoWM. `assets/loom.svg` es el icono de escritorio: `scripts/install.sh` lo instala en `hicolor` y `loom.desktop` lo referencia con `Icon=loom`.
- Local abre la imagen en una vista modal de LOOM y conserva el búfer al confirmarla en el editor. La GUI usa `PreparedExtraction` para generar una sola paleta y reutiliza el análisis si coinciden el archivo, el algoritmo y la semilla. El catálogo de Tinty toma las muestras de `tinty list --json` y lee YAML cuando faltan los colores o se abre un tema.
- Las aplicaciones integradas se habilitan en `~/.config/color-engine/settings.toml`; terminales activadas respetan la presencia de su configuración. `overrides.focus` y `overrides.border` afectan `focus_color` y `border_color`; los demás roles alimentan el motor de Aspire. Los overrides ANSI por plantilla están en `template_ansi`.
- `aspire_core::targets` reúne consumidores, publicadores, plantillas y recargas. Una app Rust puede consumir la paleta con `aspire_core::colors::load_theme_colors()`; para integrarla en el catálogo usa el registro de ese módulo, no la GUI de LOOM. Los destinos propios se importan a `~/.config/theme-engine/loom-targets/` por la misma API. Aspire publica su salida bajo `current/`, sin ejecutar la plantilla. Al desactivar un destino propio se omite su salida y se conserva el original.
- La regla `^loom$` vive en `~/.config/mango/rule.toml`. No bajes la versión de Slint a 1.14: su renderizador software podía solicitar un callback de Wayland sin presentar el fotograma.

## Cambiar y validar

```sh
cd ~/.dots/aspire/loom
cargo fmt --all
cargo clippy --locked --workspace -- -D warnings
cargo test --locked --workspace
cargo run --locked -p loom-gui --bin headless_layout -- /tmp/opencode/loom-layout
cargo build --release --locked -p loom-cli -p loom-gui --bin loom --bin loom-gui
bash scripts/install.sh
```

Si cambias un control, comprueba su callback de Slint, su acción Rust y los datos del snapshot. Verifica primero la ventana estrecha y luego la maximizada. Para aplicar o probar la restauración, usa un `HOME` y directorios XDG de prueba y un compositor separado: Aspire puede cambiar el tema y el fondo de la sesión. Evita llamar al backend real con permisos para señalar procesos de la sesión principal durante una prueba aislada.

Los atajos se definen en `ui/main.slint`. Los datos del usuario están separados de los binarios instalados; no reinicies el historial, los favoritos ni los esquemas al reinstalar.
