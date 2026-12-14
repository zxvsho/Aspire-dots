# Aspire Tools

Abre `aspire-tools` en una terminal y navega con las flechas. El código y el
ejecutable original siguen en `aspire-tui`; ambos nombres abren la misma app.

La opción **Límite de carga de batería** abre el selector Rofi. Consulta la
[guía del límite de batería](16-limite-de-bateria.md) para usarlo, instalar
el controlador o comprobar DKMS.

La opción **Cámara (bloquear)** abre el menú para desvincular la cámara y
descargar su controlador `uvcvideo`, dejándola inaccesible para cualquier
aplicación, o para volver a habilitarla. El bloqueo se conserva tras reiniciar
mediante `/etc/modprobe.d/aspire-camera.conf`; el cambio pide autorización con
Polkit.

## Temas de Waybar — sistema actualmente implementado

El selector y la activación de temas de Waybar funcionan por separado:

- **Fuentes**: `~/.dots/assets/waybar-themes/<slug>/` y
  `~/.dots/assets/custom-themes/<slug>/`. Cada tema puede incluir
  `config.jsonc`, `style.css` y metadatos `theme.toml`.
- **Tema activo**: `~/.config/waybar/current` guarda el slug; el selector
  prepara `config.jsonc` y un `style.css` que importa la paleta actual y
  el CSS del tema.
- **Colores**: los estilos consumen `colors.css` generado por el
  theme-engine, evitando fijar la paleta en el tema. Al cambiar la paleta,
  Waybar se reinicia para cargar los colores nuevos.
- **Selector**: `~/.dots/aspire/aspire-menu/actions/Style/MenuBar/selector.sh`
  lista los temas, aplica el elegido y revierte al anterior si Waybar no
  puede arrancar con la configuración nueva.
- **Atajo**: `SUPER+ALT+b` abre el selector desde Mango; el menú Aspire
  también lo invoca desde Style → Menu Bar.
- **Alcance actual**: el selector aplica temas existentes; crear/editar
  temas desde una TUI de `aspire-tools` todavía no está implementado.
- **Tema activo comprobado**: `simple-bar`.

Pendiente de decisión para el módulo de temas:

- ¿Extender `colors.css.tpl` con los slots ANSI (`color0`…`color15`)
  para que los temas tengan acentos tematizados, o solo los 8 canónicos?

## Perfiles de energía — menú Rofi

El clic del módulo `battery#bat1` y `SUPER+p` abren el menú Rofi de perfiles:
`~/.dots/scripts/rofi/power-profiles/power-profiles.sh`. Consulta
[08-rofi.md](08-rofi.md#menú-de-perfiles-de-energía-superp) para el detalle de
las opciones y del tema.

La antigua TUI `aspire-battery` se eliminó junto con su applet. Hoy no existe
`~/.dots/aspire/aspire-battery/` ni un binario `aspire-battery`; el estado de
la batería y el consumo se muestran en el propio menú Rofi y en Waybar.

## Temas de tinty — módulo previsto

Sin diseñar aún. Punto de partida conocido:

- Los esquemas tinty vivos están en `~/.local/share/tinted-theming/tinty/`
  (se parsean como datos, no se ejecutan).
- `aspire-bg` ya abre un selector/genera esquemas desde
  aspire-menu → Background → Tema base16/24.
- El módulo de temas de `aspire-tools` debería unificar: crear → previsualizar
  → guardar → aplicar, guardando el esquema resultante como entrada tinty
  y aplicándolo vía `aspire-bg`.

## Relación con lo existente

- `aspire-themes` (SCTK y `tiny-skia`): selector retro con vista previa del fondo y la paleta.
  Su relación con las funciones de temas de `aspire-tools` queda por definir.
- `aspire-menu` → menú "Menu Bar": ya invoca al selector de tema de
  Waybar (`actions/Style/MenuBar/selector.sh`). La TUI todavía no lo
  reemplaza ni lo integra.
- `07-theme-engine.md`: cómo se generan los archivos `current/`; el
  `colors.css.tpl` es el único template a tocar para dar más slots de
  color a waybar.
