# 04 — aspire-clip (portapapeles con vista previa)

Menú del portapapeles estilo tu captura: lista a la izquierda,
vista previa a la derecha (texto completo o imagen), tamaño medio,
apertura rápida.

---

## Qué es y estado actual

- Binario aparte en Rust + **SCTK + tiny-skia + cosmic-text** (layer-shell
  `zwlr-layer-shell-v1`), con una pila visual similar a `aspire-menu`:
  `.dots/aspire/aspire-clip/`. Sin GTK.
- Lee el historial de **cliphist**
  (`cliphist list` → `id\tvista`, `cliphist decode <id>` por selección),
  que guarda texto e imágenes. La UI y el backend están separados
  (`clipboard.rs`); la captura en proceso **no** está implementada a
  propósito: exigiría un daemon residente, y el diseño es "se lanza, copias y muere".
- Nada residente: se lanza, copias con `Enter` y muere. Sin app-id de
  D-Bus para abrir en ~150 ms como aspire-menu.
- Reutiliza `aspire-core` (`colors::load_theme_colors`) para los colores y
  `aspire-graph` para primitivas gráficas. `aspire-menu` usa tiny-skia
  directamente y no depende de estas crates.
- Paleta del theme-engine **en vivo** (inotify): matugen/tinty recargan
  fondo/selección/texto sin reiniciar.
- `aspire-graph` queda disponible para otras apps layer-shell; `aspire-menu`
  no lo consume actualmente.

## Requisito: historial de cliphist

Fuente: **cliphist**. En `autostart.sh` del compositor puede lanzarse el
vigilante:

```
wl-paste --type text --watch cliphist store &
wl-paste --type image --watch cliphist store &
```

El vigilante vive en `~/.config/mango/autostart.sh` (sección "Portapapeles",
añadido al activar cliphist): `wl-paste --type text --watch cliphist store` y su
pareja `--type image`. Hasta que se copie algo no existe ninguna entrada y
`cliphist list` responde `opening db: please store something first` (rc=1) —
la app lo interpreta como historial vacío. Límite en código: últimas 50.
Gestión: `cliphist delete-query <texto>` / `cliphist wipe`.

## Protocolos de portapapeles (MangoWC)

MangoWC anuncia **`zwlr-data-control-v1`** y **`ext-data-control-v1`**
(verificado en el binario del compositor). Son los que usan
`cliphist`/`wl-paste` para el vigilante; `aspire-clip` no los implementa
en proceso: delegarlo en el watchdog externo mantiene la arquitectura
"se lanza, copias y muere" sin daemons ni bucles. Si `cliphist` faltara,
la alternativa válida sería un servicio `wl-paste --watch`, no tocar la app.
La restauración se hace con `wl-copy` (`--type image/...` para imágenes).

## Compilar, probar y desplegar

```bash
~/.dots/build.sh aspire-clip     # release → ~/.dots/bin/aspire-clip + symlinks en ~/.local/bin
cd ~/.dots/aspire/aspire-clip
cargo test                        # 18 tests unitarios
timeout 3 ~/.local/bin/aspire-clip   # probar: 124 = abre bien
```

Binario vivo: `~/.local/bin/aspire-clip` → `~/.dots/bin/aspire-clip`
(lo gestiona `build.sh`; `--no-link` compila sin tocar los enlaces).

Bind (interruptor, como el menú):

```toml
[bind.default]
"SUPER+v" = "spawn_shell,pkill -x aspire-clip || ~/.local/bin/aspire-clip"
```

## Diseño (fijo 880×520, centrado)

```
┌──────────────────────────────┬───────────────────────────┐
│ Search...                    │                           │
│ ▸ primera coincidencia       │   vista previa del        │
│   segunda línea              │   seleccionado:           │
│   📷 captura.png             │   texto completo (scroll) │
│   ...                        │   o imagen escalada       │
│                              │                           │
│                              │   Enter copiar · Esc cerrar│
└──────────────────────────────┴───────────────────────────┘
```

- Izquierda (438 px): buscador + lista filtrable (subcadena,
  insensible a mayúsculas), scroll con rueda si hay muchas. Fila
  seleccionada en color `selected` con texto `selectedtext`.
- Derecha (441 px): vista previa de texto monoespaciada (15 px,
  envuelta a palabra, scroll con rueda) o imagen decodificada y
  premultiplicada, escalada ≤401×486 conservando proporción
  (nunca desborda). Separador vertical de 1 px entre paneles.
- Sin animación de tamaño (ventana fija; el contenido hace scroll).
- Si `cliphist` no está instalado o no responde, la lista muestra un
  diagnóstico claro (cómo lanzar el vigilante) en vez del silencioso
  "sale vacío".

## Atajos

| Tecla | Efecto |
|---|---|
| `Enter` | Copia lo seleccionado (`wl-copy`, imagen con `--type image/png`) y cierra |
| `Esc` | Cierra sin copiar |
| `↑` / `↓`, `Ctrl+j` / `Ctrl+k` | Mueve la selección (actualiza la vista previa) |
| `Ctrl+h` | Limpia la búsqueda |
| `Ctrl+l` | Copia como `Enter` |
| `Ctrl+Backspace` | Borra la palabra anterior de la búsqueda |
| Clic sobre una fila | Selecciona la fila (y actualiza la vista previa) |
| Clic sobre la fila ya seleccionada | Copia como `Enter` |
| Rueda del ratón | Desplaza la lista o la vista previa, según el panel |

## Problemas comunes

| Síntoma | Causa probable | Solución |
|---|---|---|
| Sale vacío o muestra "cliphist no está instalado" | No corre el vigilante / no hay historial / `cliphist` no está instalado | La lista muestra el diagnóstico con los comandos del vigilante; lanzar `wl-paste --type text --watch cliphist store &` (y el de `image`) |
| No aparece imagen | `filePath` apunta a fichero borrado (`tmp_files` limpiado) | Re-copiar la imagen |
| No copia | Falta `wl-clipboard` | Instalar `wl-clipboard` (`wl-copy`/`wl-paste`) |
| No abre | Ver parte 03 (mismo arranque que aspire-menu) | `timeout 3 ~/.local/bin/aspire-clip` debe dar 124 |