# 10 — aspire-team

Frontend TUI (ratatui) para [Aurelia](https://github.com/Drackrath/Aurelia), el
cliente de Steam por línea de comandos en Rust. Aspire-team llama a
`aurelia --json <comando>` como subproceso y muestra el resultado en una
interfaz retro inspirada en LazyVim.

---

## Qué es y estado actual

- Binario único en Rust con **ratatui 0.29** (crossterm). Sin dependencias
  gráficas: funciona en cualquier terminal.
- Barra de pestañas horizontal, línea de estado, tecla líder (Space) con
  which-key, overlays modales y soporte de ratón.
- 15 temas: Retro82, Terminal, Sistema, Everforest, Miasma, Kanagawa,
  Material, Synthwave84, Osaka Jade, Ambar, Gruvbox, Nord, Dracula,
  TokyoNight, Catppuccin Mocha.
- El tema **Sistema** lee `~/.config/theme-engine/colors.css` (o `colors.rasi`)
  y se recarga cuando `color-engine.sh` cambia los colores.
- Backend: Aurelia gestiona juegos de Steam de la cuenta con sesión iniciada.
  Aspire-team no ejecuta `.exe` sueltos.
- Fuente del código: `~/.dots/aspire/aspire-team/` (o donde se clone).
- Repo: https://github.com/zxvsho/Aspire-Team

---

## Compilar, probar y desplegar

```bash
cd ~/.dots/aspire/aspire-team
cargo build --release          # compilar
./target/release/aspire-team   # probar
cargo install --path .         # instalar en ~/.cargo/bin
```

O con el script automatizado (instala Rust, Aurelia y compila):

```bash
curl -fsSL https://raw.githubusercontent.com/zxvsho/Aspire-Team/main/install.sh | bash
```

Dependencias: toolchain Rust (1.97+), Aurelia (`yay -S aurelia` en Arch).

---

## Configuración

- `~/.config/aspire-team/config.toml` — tema seleccionado:
  ```toml
  theme = "Sistema"
  ```
- `~/.config/aspire-team/logo.txt` — logo ASCII que se muestra en Inicio.
- Variable `ASPIRE_AURELIA_BIN` para usar otro binario de aurelia.

---

## Estructura

```
src/
  main.rs     bucle de eventos, suspensión de TUI para comandos interactivos
  app.rs      estado, teclado, ratón, trabajos en segundo plano, overlays
  ui.rs       render con ratatui
  actions.rs  catálogo de acciones con plantillas de argumentos
  backend.rs  spawn_job, parseo JSON, extract_games, Game
  patch.rs    parches locales (copia carpeta con respaldo y reversión)
  theme.rs    15 temas + carga dinámica del tema Sistema
```

Pantallas: Inicio, Biblioteca, Instalaciones, Tienda, Mods y parches,
Complementos, Social, Sistema.

---

## Controles

### Teclado (vim)

| Tecla | Acción |
|---|---|
| `j` `k` | barra lateral: navegar secciones · contenido: mover |
| `Enter` | seleccionar sección / ejecutar acción |
| `l` | entrar al contenido |
| `h` | volver a la barra lateral |
| `gg` `G` | inicio / fin |
| `gt` `gT` | sección siguiente / anterior |
| `g1`..`g8` | ir a la sección N |
| `0` `$` | inicio / fin de la lista |
| `Ctrl-d` `Ctrl-u` | media página |
| `Ctrl-f` `Ctrl-b` | página completa |
| `H` `M` `L` | arriba / centro / abajo |
| `/` `n` `N` | filtrar · siguiente · anterior |
| `Space` | tecla líder (which-key) |
| `:` | comando libre de aurelia |
| `T` | cambiar tema |
| `v` | alternar resultado formateado / crudo |
| `[` `]` `J` | cambiar de trabajo · panel de trabajos |
| `?` | ayuda |
| `q` `Ctrl-c` | salir |

### Ratón

- Rueda arriba/abajo: navegar.
- Clic en pestaña: cambiar de sección.
- Clic en lista: seleccionar juego/acción.
- Clic derecho: cerrar overlay.

### Biblioteca

| Tecla | Acción |
|---|---|
| `/` | filtrar |
| `i` | alternar solo instalados |
| `p` | jugar |
| `o` | opciones de lanzamiento |
| `I` | instalar |
| `u` | actualizar |
| `K` | información |
| `a` | menú completo del juego |

---

## Plugins y complementos (vía Aurelia)

| Plugin | Acceso en Aspire-team |
|---|---|
| Proton | Complementos → Proton: listar / instalar / predeterminado / desinstalar |
| umu-launcher | Complementos → umu: estado / activar / instalar / desinstalar |
| luxtorpeda | Complementos → luxtorpeda: estado / activar / instalar / desinstalar |
| Steam Runtime (Wine) | Complementos → Steam runtime: instalar / iniciar sesión / reparar |
| Scripts de lanzamiento | Mods y parches → Scripts: crear / ver / eliminar |
| Parámetros de lanzamiento | Biblioteca → `o` (opciones) |
| Parches y mods locales | Biblioteca → Enter → "Aplicar parche/mod local" |
| Workshop | Mods y parches → Workshop: explorar / instalar / suscribirse |
| Depots / versiones | Mods y parches → Depots, Ramas, Degradar, Fijar versión |

---

## Temas

`T` abre el selector. Incluye 15 temas:

```
Retro82 · Terminal · Sistema · Everforest · Miasma · Kanagawa
Material · Synthwave84 · Osaka Jade · Ambar · Gruvbox · Nord
Dracula · TokyoNight · Catppuccin Mocha
```

- **Terminal**: usa la paleta ANSI de tu terminal.
- **Sistema**: lee `~/.config/theme-engine/colors.css` (o `colors.rasi`).

---

## Parches locales

Biblioteca → Enter → "Aplicar parche/mod local": copia una carpeta sobre el
juego con respaldo en `.aspire-backup/`; "Revertir" lo deshace.
`aurelia verify` restaura los archivos originales.

---

## Notas

- Aurelia gestiona la sesión de Steam por su cuenta: si ya tienes Steam con
  sesión iniciada, la reutiliza; si no, puedes iniciar sesión desde la app.
  No se requiere tener Steam instalado.
- Códigos de salida propios de Aurelia: 80-84 (login QR), 85 `disk_full`,
  86 `offline`, 87 `steam_config_mismatch`.
- `aurelia --json capabilities` devuelve el esquema completo (fuente de
  verdad).
- Config de Aurelia: `~/.config/Aurelia` (movible con `AURELIA_CONFIG_DIR`).

---

## Créditos

- **Aurelia** — https://github.com/Drackrath/Aurelia (cliente de Steam por
  línea de comandos en Rust). Aspire-team es un frontend que llama a
  `aurelia --json`.
- **ratatui** — https://github.com/ratatui/ratatui (framework TUI en Rust).
- **LazyVim** — inspiración para la barra de pestañas, línea de estado y
  tecla líder.

Licencia: GPL-3.0-or-later.