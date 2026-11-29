# 07 — theme-engine (plantillas de tema)

Motor de renderizado de configuración compartido por `aspire-bg` y los
consumidores de `aspire-core`. La sustitución de tokens y publicación de
archivos se hace en Rust; no ejecuta scripts shell para generar
configuración.

## Flujo

1. `aspire-bg` obtiene la paleta desde Matugen o desde el esquema Tinty
   activo.
2. `aspire-core` lee `~/.config/theme-engine/templates/<app>.tpl`.
3. Sustituye tokens y rechaza los desconocidos, mal formados o ausentes.
4. Escribe todos los resultados en un staging temporal, valida nombres,
   archivos y ausencia de tokens pendientes.
5. Renombra staging a un directorio publicado y crea un symlink temporal.
   `std::fs::rename` reemplaza `~/.config/theme-engine/current`
   atómicamente.
6. El directorio renderizado anterior se elimina después del cambio; no
   se conserva historial ni existe rollback.

El staging, el directorio publicado y el symlink están bajo
`~/.config/theme-engine`, en el mismo filesystem. Si `current` existe
como directorio real (no symlink), la operación falla sin reemplazarlo.
Si aún no existe `templates/`, el motor conserva el flujo de paleta
canónica previo y no cambia `current`.

## Tokens

Los colores se insertan como `#RRGGBB`:

| Token | Valor |
|---|---|
| `${bg}` | Alias de `${background}` |
| `${fg}` | Alias de `${foreground}` |
| `${background}` | Fondo |
| `${background_alt}` | Fondo alternativo |
| `${foreground}` | Texto principal |
| `${selected}` | Color de selección |
| `${selectedtext}` | Texto de selección |
| `${active}` | Color activo |
| `${urgent}` | Color urgente |
| `${color0}`…`${color15}` | Slots ANSI |

Tinty proporciona los 16 slots leyendo los datos del esquema sin
ejecutarlo. Matugen los deriva de roles de su paleta Material y usa roles
canónicos como fallback.

Ejemplo `~/.config/theme-engine/templates/foot.ini.tpl`:

```ini
background=${color0}
foreground=${color15}
selection-background=${selected}
selection-foreground=${selectedtext}
```

El nombre de salida será `foot.ini` dentro de
`~/.config/theme-engine/current/`. Las plantillas son archivos planos,
sin subdirectorios ni ejecución de comandos.

## Recarga de aplicaciones y datos de esquemas

Después de aplicar la paleta, `aspire-core` conserva las señales y
comandos de recarga existentes para Mango, Mako, terminales y Waybar.
Waybar se declara explícitamente en `~/.config/theme-engine/targets.toml`:

```toml
[waybar]
signal = "SIGUSR2"
process = "waybar"
```

Así recarga `config.jsonc` y `style.css` al final de `apply_system()` y toma
los `@define-color` nuevos de `current/colors.css`. Sin esa entrada, GTK
puede conservar en caché la paleta anterior y la barra queda con los colores
del tema anterior hasta reiniciarla a mano.

Las plantillas de terminales/rofi de `~/.config/tinty/config.toml` están
desactivadas: `aspire-core` es el único que escribe `foot/colors-dark.ini`,
`rio.toml` y `rofi/colors/matugen-wallpaper.rasi` desde la paleta aplicada,
así que el color de fuentes y selección coincide con el tema Tinty activo. El
destino `[rio]` de `targets.toml` toca también `themes/aspire.toml` y
`themes/matugen.toml` para que Rio recargue el tema, no solo `config.toml`.

El tema `simple-bar` usa el acento del tema con `alpha(@accent, 0.85)` en
texto e iconos (más suave, sin dejar de ser el color del sistema). Se corrigió
un `@define-color urgent @urgent;` autorreferencial que impedía resolver la
paleta al recargar.

Los consumidores que leen `colors.rasi` buscan primero
`current/colors.rasi` y luego el archivo canónico anterior en la raíz.

Los esquemas Tinty y personalizados siguen siendo entradas en
`~/.local/share/tinted-theming/tinty/`; no se copian al directorio
`current/`. Los scripts estándar y los YAML custom se parsean como datos
y no se ejecutan para renderizar configuración. El tema activo se
reemplaza, no se versiona.

## Atomicidad al aplicar un tema

`themes::apply_package` funciona en tres fases:

1. **Preflight**: resuelve el esquema, construye la paleta (valida
   `colors.toml`), elige el fondo y comprueba que las fuentes/iconos
   incluidos existan. Si algo falla, no se ha tocado ningún archivo.
2. **Snapshot**: guarda en memoria el contenido de los archivos pequeños
   que se van a reescribir (`theme-engine/*`, `kitty/theme.conf`,
   `mako`, `walker`, `mango`, GTK, estado, enlaces de fuente/iconos y los
   valores de `gsettings`). Son unos pocos KB, así que el coste es
   despreciable.
3. **Aplicación**: escribe paleta, renderiza plantillas (con un journal
   que permite volver al render anterior), terminales, fuente, iconos y
   fondo. Si cualquier paso devuelve error, se restaura el snapshot, se
   recarga todo con el tema anterior y se devuelve el error original.

La recarga de programas (`reload_all`) se hace una sola vez al final, no
entre pasos intermedios. El render de plantillas ya era atómico por sí
mismo (staging + intercambio de `current`); ahora además se puede
deshacer. En la práctica la aplicación sigue tardando lo mismo: el
snapshot añade un par de lecturas pequeñas y dos `gsettings get`.

Todos los flujos de color aplican con la misma transacción:

- `themes::apply_package` (tema con paquete): fases preflight, snapshot,
  aplicación, rollback.
- `theme_engine::apply_tinty_scheme` (esquema tinty suelto, p. ej.
  `base16-aspire-dracula`): igual, vía `apply_palette_transaction`.
- `theme_engine::apply_matugen` (wallpaper → matugen): mismo snapshot y
  transacción, que además cubre las plantillas de matugen (kitty, foot,
  rofi, ghostty) que matugen escribe por sí solo antes de devolver la
  paleta.

## Código y pruebas

- `../aspire/core/src/theme_engine.rs`: tokenización, renderizado,
  staging, validación y cambio atómico.
- `../aspire/core/src/transaction.rs`: snapshot y rollback de la
  aplicación de un paquete de tema.
- `../aspire/core/src/colors.rs`: lector semántico y slots ANSI.
- Validación: `cargo test --manifest-path .dots/aspire/core/Cargo.toml`.
