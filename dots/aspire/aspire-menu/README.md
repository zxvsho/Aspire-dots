# aspire-menu

Menú global para Aspire escrito en **Rust** con Wayland *layer-shell*:
`smithay-client-toolkit` + `wlr-layer-shell` + `wl_shm` + `tiny-skia` (píxeles) +
`cosmic-text` (texto/glifos). **Sin GTK, Qt, Electron, Tauri, Slint ni egui.**

Es la **implementación canónica** de `aspire-menu` desde la migración a `.dots/`:
mismo contenido, misma navegación, búsqueda, atajos, colores del tema y fuente
JetBrainsMono Nerd Font que la versión GTK4 retirada — con una huella de recursos mucho menor.

## Estado

- Supersuperficie layer-shell **Overlay**, sin anclas (el compositor centra),
  **320 px** de ancho fijo, **alto dinámico** (crece y se encoge según el contenido),
  `keyboard_interactivity = EXCLUSIVE`, sin decoraciones. `Escape` cierra.
- Sin proceso residente ni demonio: arranca, muestra y termina. Bucle de eventos
  **bloqueante**, sin *polling*, redibuja solo ante cambios de estado/contenido.
- Alto dinámico: 50 px de cabecera + 10 px padding superior + 46 px por fila +
  16 px padding inferior. Buscar texto que reduce las filas **encoge la ventana**;
  borrar la búsqueda o entrar a un submenú la **vuelve a crecer** (vía `set_size`,
  double-buffered, aplicado en el siguiente commit).
- El redimensionado entre tamaños es una **animación leve de 160 ms** con
  *ease-out* cúbico (la misma `ANIM_SECS = 0.160` del menú real), interpolando
  la altura y aplicando `set_size` frame a frame mientras dura; fuera de esos
  ~160 ms no se piden *frame callbacks* ni hay trabajo por frame.
- **Recarga del tema en vivo**: un vigilante `inotify` (sin *polling*) observa
  `~/.config/theme-engine/` y el directorio `current` resuelto (los colores
  suelen vivir en `.rendered-*`). Cuando matugen/tinty reescriben la paleta o
  re-apuntan el symlink `current`, el menú **cambia de color al instante sin
  reiniciarlo**. La CPU en reposo sigue en 0.000 % (un único `poll` sobre el
  socket de Wayland y el fd inotify).
- **Auto-repetición de tecla**: Wayland no repite teclas por sí solo (el
  compositor envía `repeat_info` rate/delay y el cliente decide). Mientras se
  mantiene ↓/↑, texto o Retroceso, el menú repite con un temporizador propio
  integrado en el mismo `poll` (invisible para el CPU fuera de ese gesto).
  Si el compositor es `wl_keyboard` v10 (repite él), se usan esos eventos y el
  temporizador local se desactiva solo.
- Funciona igual con **teclado y ratón**: pulsar una fila ejecuta la acción
  (o entra al nivel) exactamente igual que `Enter`, y también ajusta el
  tamaño de la ventana.

## Requisitos

- Sesión Wayland con `zwlr_layer_shell_v1` (MangoWC, Sway, Hyprland…).
  Sin él, el binario sale con un error claro.
- JetBrainsMono Nerd Font en `/usr/share/fonts/TTF/` (fallback: escaneo del sistema).
- `menu.toml` en `$ASPIRE_MENU_CONFIG` o `$HOME/.config/rofi-menu/menu.toml`
  (mismo comportamiento que el menú real).

## Compilar y desplegar

```bash
~/.dots/build.sh aspire-menu     # release → ~/.dots/bin/aspire-menu + symlinks ~/.local/bin
./target/release/aspire-menu --bench 500   # 500 frames de render (CPU)
./target/release/aspire-menu --help
```

## Tests

```bash
cargo test
```

14 tests: carga del árbol, navegación root→submenú→atrás, búsqueda con ruta
(`Go › Settings`), activación de acciones, modo Engine, y **alto dinámico**
(encoge en submenú/búsqueda sin resultados y crece al volver).

## MangoWC

El menú usa el **mismo namespace de layer-shell que la versión GTK4**
(`aspire-menu`), por lo que la regla existente

```
layer_rule=no_animation:1,layer_name:aspire-menu
```

sigue aplicándose igual. Cámbialo en `src/layer_shell.rs` si prefieres distinguir.

## Paridad funcional con la versión GTK4 retirada

| Aspecto | Estado |
|---|---|
| Contenido/niveles desde `menu.toml` (root, 10 items) | ✅ real |
| Navegación root → submenú → acción/toggle | ✅ |
| Verificación de glifos Nerd Font PUA en filas | ✅ |
| Búsqueda difusa (prefijo > contiene) + ruta padre como *hint* | ✅ |
| Límite de 9 resultados en búsqueda (solo root/style para Engine) | ✅ |
| Ctrl/Alt+H retroceder · Ctrl/Alt+J/K mover · Ctrl/Alt+L activar | ✅ |
| Flechas, Home/End, Tab/Shift+Tab, Ctrl+U, Ctrl+Backspace(pelado), Enter | ✅ |
| Escape cierra · Ctrl/Alt+H desde Engine vuelve a `Go` | ✅ |
| Colores **en vivo** (inotify) de `~/.config/theme-engine/current/colors.rasi`: matugen/tinty cambian el menú sin reiniciarlo | ✅ |
| Toggles con estado leído de `~/.config/color-engine/active`, etc. (✓) | ✅ |
| Nivel Engine virtual (`matugen`/`tinty`) vía `aspire-bg --set-engine` | ✅ |
| Acciones con `bash -c` + `setsid`, igual que el real | ✅ |
| Estilo: 320 px, radio 0, borde 1 px `selected`, seleccionada con `selected`/`selectedtext` | ✅ |
| Animación de redimensionado (encoger/crecer, 160 ms ease-out) | ✅ | ✅ (via cambio de altura animada) |
| Escala de ventana > 1 (buffer a escala del monitor) | ❌ (se dibuja a escala 1) |
| Escribir estados de toggles en disco | ❌ (el real tampoco lo hace) |

Lotes de búsqueda, navegación y activación verificados por tests y por el
renderizado real (ver capturas comparativas en `/tmp/opencode/*.png`: idéntica
posición, tamaño, colores, iconos y disposición que `~/.local/bin/aspire-menu`).

## Arquitectura

| Módulo | Responsabilidad |
|---|---|
| `main.rs` | CLI (`--bench`, `--help`) y arranque |
| `wayland.rs` | Conexión, superficie layer-shell, bucle `poll` unificado (Wayland + inotify tema + temporizador de repetición), dispatch de teclado/puntero, redimensionado dinámico animado, `spawn_action` (bash -c + setsid) |
| `layer_shell.rs` | Creación Overlay sin anclas, teclado EXCLUSIVE, `set_size` inicial |
| `menu.rs` | Modelo: parseo `menu.toml`, navegación, ranking de búsqueda, items Engine, rutas padre |
| `ui.rs` | Layout, estado, hit-test, dibujo de cabecera/filas |
| `renderer.rs` | Primitivas tiny-skia (rect redondeado, swizzle RGBA→BGRA para `wl_shm/ARGB8888`) |
| `text.rs` | `cosmic-text` + JetBrainsMono Nerd Font (producción de buffer y caché de glifos persistente) |
| `theme.rs` | Paleta desde `colors.rasi` + recarga en vivo (`reload_theme_colors`), medidas (320 px, filas de 46 px…) |
| `input.rs` | Traducción teclado → `Action` |
| `bench.rs` | Benchmark de render sin Wayland (`--bench N`) |

## Rendimiento (medido en MangoWC, sesión real, monitor local)

Metodología: el **tiempo hasta el primer `attach`+`commit`** se mide con
`WAYLAND_DEBUG=1` y un lector Python que cronometra la primera línea con
`attach` seguida de `commit` (9 ejecuciones; la mitad del tiempo es GTK/GDK
en el caso real). **RSS/PSS**: mediana de 7 procesos en reposo vía
`/proc/<pid>/status` + `smaps_rollup`. **CPU en reposo**: mediana de 5
ventanas de 2 s, 2 s después de lanzar. **Render**: `--bench 500` interno
(buffercompleto swizzle incluido). Ambos menús con la misma `menu.toml` y el
mismo tema; ninguno ejecuta acciones destructivas.

| Métrica | `aspire-menu` (SCTK, actual) | `aspire-menu` (GTK4, retirada) | Factor |
|---|---|---|---|
| Arranque hasta 1er frame (mediana) | **15.4 ms** (8.7–20.5) | **133.3 ms** (124.6–145.1) | ~8.6× |
| RSS en reposo | **7.8 MB** | **55.8 MB** | ~7.2× |
| PSS en reposo | **5.2 MB** | **36.4 MB** | ~7.0× |
| VmSize | 11.9 MB | 1035.4 MB | ~87× |
| CPU en reposo (tras 2 s) | **0.000 %** | ~4.00 % | ∞ |
| Coste de render por frame (bench 500) | **0.308 ms** (~3 kHz teórico) | n/d | — |
| Tamaño del binario | 3.24 MB | 0.90 MB | 3.6× mayor |
| Dependencias `.so` compartidas | 6 | 114 | ~19× |
| Proceso residente / demonio | no | no | = |
| Animación continua con el menú abierto | no | GTK frame clock (~4 % CPU) | — |

El coste de render por navegación está acotado por `--bench` (0.3 ms ≪
16.6 ms), por lo que un frame completo por cada cambio de estado es gratis
en la práctica. La CPU en reposo del menú SCTK es exactamente 0 (medido
0.000 %): el bucle bloquea en un único `poll` sobre el socket de Wayland y
el fd de inotify del tema, con *timeout* solo si hay una tecla mantenida
(temporizador de repetición); los *frame callbacks* se piden únicamente
durante los ~160 ms de la animación de redimensionado; fuera de ella, la
CPU en reposo es exactamente 0.

### Reproducir las mediciones

```bash
# Arranque hasta el primer attach+commit (lee WAYLAND_DEBUG)
python3 /tmp/opencode/measure-launch.py proto   # o: real
# Memoria y CPU
python3 /tmp/opencode/measure-mem.py proto      # o: real
python3 /tmp/opencode/measure-cpu.py  proto     # o: real
# Coste de render puro (CPU, sin Wayland)
./target/release/aspire-menu --bench 500
```

Los colores se leen de `colors.rasi` al arrancar y se **recargan en vivo**
mientras el menú está abierto: un vigilante `inotify` detecta tanto las
reescrituras atómicas (mv + rename sobre `colors.rasi`) como el re-apuntado
del symlink `current` a un nuevo `.rendered-*` (el mecanismo exacto que usan
matugen/tinty en esta instalación). Verificado visualmente con `grim`
(capturas `live-1-red/2-blue/3-rewritten.png` en `/tmp/opencode/`): la paleta
del menú cambia al instante sin cerrar ni reabrir. `ASPIRE_MENU_DEBUG_TIMING=1`
imprime además un `eprintln` con los milisegundos hasta el primer frame
(solo cuando la variable existe).

## Limitaciones conocidas

- Si `~/.config/theme-engine/` no existe o no se puede vigilar (`inotify`
  agotado, permisos), el menú arranca igualmente y usa los colores leídos en
  ese instante; la recarga en vivo queda desactivada en silencio.
- Dibuja a **escala 1** (sin `fractional-scale` ni `buffer_scale`); monitores
  HiDPI verán el menú con densidad 1.
- Sin la **animación de entrada** (fade 160 ms desde opacidad 0) del GTK4.
  La versión actual solo anima el **alto** al encoger/crecer (misma duración y
  curva, pero interpolando el tamaño en lugar de la opacidad).
- La animación de alto no se puede verificar con el bench (`--bench` no
  abre superficie): se valida visualmente sobre el compositor.
- Los **toggles no escriben** su estado en disco (el menú real tampoco lo
  hace: reflejan archivos de estado externos y su pulsación no hace nada).
- No implementa la **fade-out** al cerrar ni el foco de cursor animado.

## Acciones verificadas en sesión

Apertura/cierre, navegación visual e iconos verificada con `grim`.
No se ejecutó ninguna acción de sistema (apagado, cierre de sesión): las
pruebas usaron submenús y búsqueda; las acciones peligrosas solo se disparan
con Enter explícito, igual que en el menú real.
