# aspire-clip

Portapapeles con vista previa (texto completo o imagen). Binario en Rust,
superficie **layer-shell** (`zwlr-layer-shell-v1`) con SCTK + `tiny-skia` +
`cosmic-text` — sin GTK. Se lanza bajo demanda y muere al copiar.

## Qué hace

- Lee el historial de `cliphist` (texto e imágenes).
- Lista filtrable a la izquierda, vista previa a la derecha (monoespaciada
  o imagen escalada).
- Ventana fija 880×520, centrada. Colores Tinty del theme-engine **en vivo**
  (inotify; al aplicar desde Aspire BG, recarga sin reiniciarse).
- Nada residente, 0 CPU en reposo: bucle `poll` (Wayland + inotify),
  redibujado solo cuando algo cambia. Un binario, sin daemons.
- Si `cliphist` no está disponible, el panel izquierdo muestra el
  diagnóstico y cómo lanzar el vigilante (nada de listas vacías mudas).

## Estructura

```
aspire-clip/
├── Cargo.toml
└── src/
    ├── main.rs        # Punto de entrada
    ├── wayland.rs     # Conexión Wayland, layer-shell, bucle poll, buffers wl_shm
    ├── ui.rs          # Estado (filtro/selección/scroll) + pintado (tiny-skia)
    ├── input.rs       # Traducción de teclas → acciones
    ├── clipboard.rs   # Backend cliphist/wl-copy (separado de la UI) + caché
    └── theme.rs       # Paleta theme-engine vía aspire-core + medidas
```

## Dependencias

- Rust toolchain
- Runtime: `cliphist` y `wl-clipboard` (`wl-copy`/`wl-paste`).
  El historial lo mantiene el vigilante `wl-paste --type text --watch cliphist store &`
  (y su pareja con `--type image`) en el autostart del compositor.
- `aspire-core` y `aspire-graph` (crates compartidos en `~/.dots/aspire/`).

## Compilar y desplegar

```bash
~/.dots/build.sh aspire-clip    # release → ~/.dots/bin/aspire-clip + symlink en ~/.local/bin
cd ~/.dots/aspire/aspire-clip && cargo test   # 18 tests
timeout 3 ~/.local/bin/aspire-clip            # probar: 124 = abre bien
```

## Bind

`SUPER+v` → `pkill -x aspire-clip || ~/.local/bin/aspire-clip` (toggle, igual que antes).

MangoWC aplica la regla `layer_rule=no_blur:1,layer_name:aspire-clip`
(nombre de *namespace* de la superficie, sin cambios).

## Notas

- El backend no implementa captura en proceso: mantiene el diseño
  "se lanza, copias y muere". MangoWC anuncia `zwlr-data-control-v1` y
  `ext-data-control-v1` (para el vigilante `wl-paste --watch cliphist`).
- Atajos: ver `~/.dots/Manual/04-aspire-clip.md`.
