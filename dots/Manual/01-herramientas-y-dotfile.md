# 01 — Herramientas del dotfile y descripción general

Cómo es este dotfile, qué programas lo forman, para qué sirve cada uno,
dónde vive su configuración y dónde aprender a usarlos.

---

## Qué es este dotfile

Dotfiles para **Arch Linux (y derivados)** con el compositor **MangoWM**
en Wayland. Filosofía:

- **Modular y script-based**: la lógica vive en `.dots/scripts/` (legacy) y
  en los crates `aspire-*` (Rust). La configuración pura en `~/.config/<app>`.
  Las herramientas se lanzan bajo demanda; `aspire-tools` reunirá varias
  funciones relacionadas en una TUI multipropósito.
- **Nada residente de cosecha propia**: lo único que corre toda la sesión
  son componentes del sistema (compositor, barra, notificaciones). El menú
  (`aspire-menu`) se lanza bajo demanda y muere al usarse. Lo mismo
  `aspire-clip`, `aspire-bg` y las demás aplicaciones `aspire-*`.
- **Color centralizado**: Aspire BG aplica esquemas Tinty y `aspire-core`
  publica la paleta compartida para las aplicaciones.
- **Un solo menú global**: `aspire-menu` (parte 03). `rofi` se usa
para el lanzador rápido de aplicaciones (`Alt+espacio`), powermenu y
   selectores de estilo.
- **Gestor de archivos principal**: `favnyr` (parte 06). `yazi` queda
  como gestor secundario en terminal para tareas rápidas.
- **Terminal principal**: `Rio` (`~/.config/rio/`). `foot` es la
  terminal secundaria (`~/.config/foot/`).
- **Scripts**: la parte 11 explica las ubicaciones, los atajos que los
  ejecutan y cuáles siguen activos o son heredados.

## Los archivos de los Dotfiles:

| Carpeta | Contenido |
|---|---|
| `~/.config/<app>` | Config de cada programa que usa el dotfile |
| `~/.dots/` | Lógica y recursos propios: `Manual/`, `aspire/` (crates Rust), `scripts/` (legacy), `assets/` |


### Compositor y sesión

| Compositor: Mangowm (configuración en TOML) |
|---|

### Login y sesión gráfica

| Programa | Para qué | Config | Aprender |
|---|---|---|---|
| **greetd + aspire-greeter** | Gestor de sesiones y login Wayland | `/etc/greetd/config.toml`; fuente en `.dots/greetd/` | [aspire-greeter](15-greetd.md) |

### Lanzadores y menú

| Programa | Para qué | Config | Aprender |
|---|---|---|---|
| **aspire-menu** | Menú global del dotfile (parte 03) | `menu.toml` (ver parte 03) | Parte 03 de este Manual |
| **rofi-wayland** | Lanzador `drun`, listas `dmenu` y powermenu | `~/.config/rofi/` | Parte 08, `man rofi` |

### Color y fondo

| Programa | Para qué | Config | Aprender |
|---|---|---|---|
| **aspire-bg** | Selector de fondos y gestión de esquemas Tinty | `~/.config/aspire-bg/` | `aspire-bg --help`, parte 05 |
| **aspire-core** | Crate compartido: motor Tinty y lectura de la paleta | `~/.dots/aspire/core/` | `cargo doc` en el crate |
| **tinty** | Gestor y aplicador de temas | `~/.config/tinty/`, temas en `~/.local/share/tinted-theming/` | `tinty --help`, `tinty list` |

### Gestor de archivos

| Programa | Para qué | Config | Aprender |
|---|---|---|---|
| **favnyr** | Gestor de archivos principal (Slint, rápido, workspaces/pestañas) | `~/.config/favnyr/config.toml` | Parte 06, `favnyr` |
| **yazi** | Gestor de archivos en terminal (secundario) | `~/.config/yazi/` | `yazi --help`, `?` dentro |
| **thunar / pcmanfm** | Gestores gráficos auxiliares | `~/.config/Thunar/`, `~/.config/pcmanfm/` | — |

### Herramientas TUI previstas

| Programa | Para qué | Estado | Aprender |
|---|---|---|---|
| **aspire-tools** | TUI disponible también como `aspire-tui` | Límite de carga (80 % / 100 %) | [Guía](09-aspire-tools.md) |
| **aspire-team** | Cliente de Steam en terminal (TUI ratatui para Aurelia) | Documentado | Parte 10 |



### Terminales y shell

| Programa | Para qué | Config | Aprender |
|---|---|---|---|
| **kitty** | Terminal principal (Wayland, single-instance) | `~/.config/kitty/` | `kitty --help`, `man kitty` |
| **foot** | Terminal secundaria | `~/.config/foot/` | `man foot`, `man foot.ini` |
| **kitty** | Terminal alternativa | `~/.config/kitty/` | `kitty --help`, `man kitty` |
| **alacritty** | Terminal alternativa | `~/.config/alacritty/` | `man alacritty` |
| **ghostty** | Terminal alternativa | `~/.config/ghostty/` | `ghostty --help` |

### Audio, red, hardware

| Programa | Para qué | Config | Aprender |
|---|---|---|---|
| **pipewire** (+ wireplumber) | Audio | — | `wpctl status`, `man wpctl` |
| **pamixer / wpctl** | Volumen desde scripts/atajos | — | `pamixer --help` |
| **brightnessctl** | Brillo desde scripts/atajos | — | `brightnessctl --help` |
| **iwd (CLI: `iwctl`) / impala** | WiFi. `iwd` corre como demonio (`/usr/lib/iwd/iwd`) y es el backend que usa **impala**; el módulo de red de Waybar abre impala con clic. | — | `iwctl --help`, `impala --help` |
| **bluetui / bluez** | Bluetooth; el módulo Bluetooth de Waybar abre bluetui con clic. | — | `bluetui --help` |
| **wiremix** | Mezclador TUI de PipeWire; lo abre el módulo de volumen de Waybar. | — | `wiremix --help` |
| **power-profiles-daemon** (`powerprofilesctl`) | Perfiles de energía; lo consulta el menú Rofi de perfiles y la TUI `aspire-battery`. | — | `powerprofilesctl --help` |

### Captura y utilidades

| Programa | Para qué | Config | Aprender |
|---|---|---|---|
| **grim + slurp** | Capturas (pantalla / región) | — | `man grim`, `man slurp` |
| **wl-clipboard** (`wl-copy`) | Portapapeles en Wayland | — | `man wl-copy` |
| **cliphist** | Historial del portapapeles (lo lee aspire-clip) | — | `cliphist --help` |
| **swaylock** | Bloqueo de pantalla | `~/.config/swaylock/` (si existe) | `man swaylock` |
| **btop / htop** | Monitor del sistema; el módulo CPU de Waybar abre btop con clic. | `~/.config/btop/` | `btop --help` |
| **fastfetch / neofetch** | Info del sistema | `~/.config/fastfetch/`, `~/.config/neofetch/` | `man fastfetch` |
| **peaclock** | Reloj en terminal | — | `peaclock --help` |
| **cava** | Visualizador de audio | `~/.config/cava/` | `man cava` |
| **mpv** | Reproductor | `~/.config/mpv/` | `man mpv` |
| **rofi-calc / rofi-emoji** | Calculadora y emojis vía rofi | — | Dentro del propio rofi |

### Editores y apps

| Programa | Para qué | Config | Aprender |
|---|---|---|---|
| **neovim** | Editor principal | `~/.config/nvim/` | `:Tutor` |
| **micro** | Editor simple | `~/.config/micro/` | `Ctrl+G` dentro |
| **zed** | Editor gráfico | `~/.config/zed/` (si existe) | — |
| **firefox / chromium** (+ forks: librewolf, helium) | Navegadores | Perfiles propios | — |

### Fuentes y theming (base)

| Programa | Para qué | Config | Aprender |
|---|---|---|---|
| **nerd-fonts** (JetBrainsMono, etc.) | Iconos y glifos del menú y la barra | `~/.config/fontconfig/` | `fc-list \| grep -i nerd` |
| **gtk-3.0 / gtk-4.0** | Tema GTK | `~/.config/gtk-3.0/`, `~/.config/gtk-4.0/` | `nwg-look` para previsualizar |
| **qt5ct / qt6ct / kvantum** | Tema Qt | `~/.config/qt*/`, `~/.config/Kvantum/` | — |
| **nwg-look** | Ajustes GTK/Qt con GUI | — | — |

### Gestión del sistema

| Programa | Para qué | Aprender |
|---|---|---|
| **pacman + yay/paru** | Paquetes oficiales y AUR | `man pacman`, `yay --help` |
| **git** | Versionado del dotfile y `Update → Dotfiles` | `man git` |
| **flatpak / appimage** | Apps extra (`Install → Store`) | `flatpak --help` |

---

## Cómo aprender cualquier herramienta (método)

1. `programa --help` (o `-h`) para uso rápido.
2. `man programa` para el detalle.
3. Mirar su carpeta en `~/.config/` — los ficheros comentados enseñan más que los wikis.
4. Probarla desde el menú (`aspire-menu`) o desde terminal antes de atarla a un bind.
