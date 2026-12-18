> [!IMPORTANT]
> **Aspire Dots ya no se desarrolla.** El proyecto continúa en **Aspire Shell**:
> https://github.com/zxvsho/aspire-shell
> No sigas enviando cambios aquí; la configuración y las apps nuevas viven en ese repositorio.

# Aspire Dots

> ⚠️ **Fase temprana**: este repositorio está en desarrollo activo. No todas las funciones están implementadas y algunas cosas pueden cambiar. Úsalo con precaución.

### Capturas

![Captura 1](assets/screenshots/screenshot-1.jpg)
![Captura 2](assets/screenshots/screenshot-2.jpg)
![Captura 3](assets/screenshots/screenshot-3.jpg)
![Captura 4](assets/screenshots/screenshot-4.jpg)
![Captura 5](assets/screenshots/screenshot-5.jpg)
![Captura 6](assets/screenshots/screenshot-6.jpg)
![Captura 7](assets/screenshots/screenshot-7.jpg)


Dotfiles para **Arch Linux / CachyOS** con **MangoWM** en Wayland: configuración
del escritorio, temas, scripts y las apps propias **Aspire** escritas en Rust.

El repositorio contiene **solo configuración y código fuente**. Las apps Aspire
se publican como binarios precompilados en
[GitHub Releases](https://github.com/zxvsho/Aspire-dots/releases). `install.sh`
los descarga y los enlaza en `~/.local/bin` sin compilar; solo recurre a
`cargo build` si la descarga falla o si se pasa `--from-source`.

## Requisitos

- Arch Linux o CachyOS (repositorios oficiales `core` / `extra`).
- `pacman` y conexión a internet.
- `base-devel`, `git`, `pkgconf` y GTK4 (`gtk4-layer-shell`) (el instalador los añade).
- `rust` solo si compilas desde fuente (`--from-source` o fallback).

El instalador funciona igual en Arch y en CachyOS porque usa los mismos
nombres de paquete de los repositorios oficiales. Para AUR detecta `paru` o
`yay`; si no existe ninguno, clona y construye `paru` automáticamente.

## Instalación en un solo comando

```bash
curl -fsSL https://raw.githubusercontent.com/zxvsho/Aspire-dots/main/bootstrap.sh | bash
```

O manualmente:

```bash
git clone https://github.com/zxvsho/Aspire-dots.git
cd Aspire-dots
./install.sh
```

El instalador:

1. Crea una copia de seguridad en `~/.aspire-backup/<fecha>/`.
2. Actualiza el sistema e instala `packages/arch.txt`.
3. Detecta o construye un helper de AUR e instala `packages/aur.txt`.
4. Copia `config/` a `~/.config/`, `dots/` a `~/.dots/` y los archivos del
   shell (`.zshrc`, `.bashrc`, `.bash_profile`, `.gitconfig`) a `~`.
5. Descarga los binarios de las apps Aspire desde el release y los deja en
   `~/.dots/bin/` (si falla, compila desde fuente).
6. Configura [aspire-greeter](dots/Manual/15-greetd.md) con `greetd`, una vista
   por monitor en Wayland con los colores del tema activo y acceso manual por
   consola en tty2/tty3. Las consolas tty1-tty3 usan la paleta Retro 82.
7. Crea los symlinks en `~/.local/bin/` y asegura el `PATH`.

El código fuente de las apps se copia de `dots/aspire/` a `~/.dots/aspire/`.
Si añades una app nueva al repositorio, el workflow la compila y publica
automáticamente en el siguiente tag. Si quitas una, usa `--prune-apps` para
borrar también la copia y el binario antiguos de `~/.dots`.

Al terminar, reinicia para entrar con el nuevo login. `install.sh` conserva
el repositorio local; `bootstrap.sh` limpia su propia descarga temporal.

### Opciones

```bash
./install.sh --skip-packages   # solo configuración y compilación
./install.sh --skip-backup     # no crea copia de seguridad
./install.sh --skip-restore    # no copia config/ ni dots/ a ~
./install.sh --skip-build      # no instala las apps ni configura el login
./install.sh --from-source     # compila las apps en vez de descargarlas
./install.sh --version v0.1.5  # usa una versión concreta del release
./install.sh --prune-apps      # borra apps locales que ya no están en el repo
./install.sh --skip-path       # no enlaza binarios ni toca el PATH
./install.sh --dry-run         # muestra las acciones sin ejecutarlas
```

### Si algo falla

El instalador no aborta por un paquete o una app concreta:

- Si falla la instalación conjunta de paquetes, reintenta **uno a uno**.
- Si falla `pacman -Syu`, intenta refrescar el llavero y seguir.
- Si no hay `paru`/`yay`, construye `paru`; si tampoco puede, omite AUR y sigue.
- Si no se puede descargar el release, compila las apps desde fuente.
- Si una app falla al compilar, **reintenta una vez** y continúa con las demás.
- Si falla el respaldo, la copia de configuraciones o los enlaces, avisa y sigue.
- Al final muestra un **resumen de avisos** con todo lo que no se pudo completar.

La copia de seguridad se crea antes de tocar nada, así que siempre puedes
recuperar `~/.config` y `~/.dots` desde `~/.aspire-backup/`.

## Estructura

```text
Aspire-dots/
├── install.sh              # Instalador Arch/CachyOS
├── bootstrap.sh            # Instalación en un solo comando
├── packages/
│   ├── arch.txt            # Paquetes oficiales (pacman)
│   └── aur.txt             # Paquetes AUR
├── config/                 # Configuraciones -> ~/.config/
├── dots/                   # Lógica y recursos -> ~/.dots/
│   ├── aspire/             # Código fuente de las apps Aspire
│   ├── assets/             # Wallpapers, iconos, temas de Waybar
│   ├── bin/                # Staging (vacío en el repo; se genera al compilar)
│   ├── Manual/             # Documentación
│   ├── scripts/            # Scripts legacy, lib.sh, rofi/ y acer-battery/
│   └── build.sh            # Compilador de apps
├── .zshrc
├── .bashrc
├── .bash_profile
└── .gitconfig
```

## Apps Aspire

| App | Qué hace | Config |
|---|---|---|
| `aspire-bg` | Selector de fondos y aplicación de la paleta de Loom. Backend por defecto: `swaybg` | `~/.config/aspire-bg/` |
| `aspire-clip` | Historial de portapapeles con vista previa (lee `cliphist`) | — |
| `aspire-menu` | Menú global del dotfile | `~/.dots/aspire/aspire-menu/menu.toml` |
| `aspire-themes` | Selector de temas con vista previa | — |
| `aspire-tui` | Menú de terminal para lanzar las apps y utilidades | — |
| `loom` / `loom-gui` | Editor de paletas: extrae, edita y aplica colores (CLI y GUI) | `~/.local/share/loom/themes/` |
| `aspire-core` | Librería compartida (motor de color y paleta). No genera binario | — |
| `aspire-graph` | Librería gráfica compartida (layer-shell, tiny-skia, cosmic-text). No genera binario | — |

Gestor de archivos principal: **favnyr** (externo). `yazi` queda como secundario.
Terminal principal: **Rio**. `foot` es la secundaria.

## Compilar a mano

```bash
~/.dots/build.sh                 # todas las apps
~/.dots/build.sh aspire-bg       # solo una app
~/.dots/build.sh --no-link       # sin recrear ~/.local/bin
~/.dots/build.sh --dry-run       # ver qué haría
```

Los binarios quedan en `~/.dots/bin/<app>` y `~/.local/bin/<app>` apunta a
ellos. `aspire-core` se compila como dependencia, pero no se instala como
ejecutable.

## Paquetes

Las listas están separadas para que sea fácil añadir o quitar cosas:

- `packages/arch.txt`: repositorios oficiales (`pacman`). Funciona en Arch y
  CachyOS.
- `packages/aur.txt`: AUR (se instala con `paru` o `yay`).

Entre otros se instalan `mangowm`, `waybar`, `tinty-git`, `nwg-look`,
`swaybg`, `rofi`, `fuzzel`, `mako`, `kitty`, `foot`, `rio`, `neovim`, `yazi`, `imv`,
`mpv`, `obs-studio`, `zen-browser-bin` y las fuentes JetBrains Mono Nerd,
Victor Mono Nerd, Noto y `ttf-ms-fonts`.

`swaybg` es el backend de fondos por defecto de `aspire-bg`.

### Apps de solo configuración

Estas apps **no se instalan**, pero su configuración se conserva en `config/`
para quien las tenga o las quiera usar después:

`nautilus`, `nemo`, `libfm`, `thunar`, `kitty`, `alacritty`, `ghostty`,
`xfce4-terminal`, `zed`, `visual-studio-code-bin`, `micro`, `chromium`,
`google-chrome`, `qalculate`, `zim`, `drawio`, `mangobar`.

## LazyVim

`config/nvim/` es la base de LazyVim. El repositorio **no incluye** los plugins
ni `lazy.nvim`. La primera vez que abras `nvim` con conexión a internet,
`lua/config/lazy.lua` clona `lazy.nvim` y LazyVim instala todo automáticamente.
No hace falta ejecutar nada más.

## Fondos y tema

- `aspire-bg` usa `swaybg` por defecto y guarda su estado en
  `~/.config/aspire-bg/config.ini`.
- La paleta se genera con `tinty` y se publica en
  `~/.config/theme-engine/colors.css`.
- Las apps Aspire leen esa paleta y se actualizan en caliente.

## Secretos y datos que no se versionan

El `.gitignore` excluye credenciales, sesiones, caches y estado de ejecución:

- `config/gh/hosts.yml`
- `config/opencode/service.json`, `config/opencode/auth.json`
- `config/pulse/`
- `config/Aurelia/`
- `config/aspire-bg/wallhaven/`
- `config/zen/`, `config/Code/`, `config/chromium/`, `config/google-chrome/`
- `config/dconf/`, historiales, backups `*.bak-*`, `config/theme-engine/.rendered-*`

Si clonaste una versión anterior del repositorio, **rota** las credenciales que
hayas tenido en `config/Aurelia/session.json`, `config/opencode/service.json` y
`config/pulse/cookie`.

## Copias de seguridad

Cada ejecución de `install.sh` guarda `~/.config`, `~/.dots` y los archivos del
shell en:

```text
~/.aspire-backup/YYYYMMDD-HHMMSS/
```

Puedes restaurar manualmente cualquier archivo desde ahí.

## Actualización

Dentro de `aspire-menu`: **Update → Dotfiles** descarga la última versión del
repositorio y actualiza `~/.dots` automáticamente.

O manualmente:

```bash
curl -fsSL https://raw.githubusercontent.com/zxvsho/Aspire-dots/main/bootstrap.sh | bash
```
EOF
echo "written"
