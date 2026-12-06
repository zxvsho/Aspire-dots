# 09 — aspire-tools (renombre y visión)

`aspire-tools` será el nuevo nombre de `aspire-tui`. El crate todavía se
llama `aspire-tui`; el renombre del código queda pendiente.

La herramienta conservará su enfoque TUI con Rust y Ratatui, pero tendrá
un alcance más amplio que un editor de temas: reunirá varias funciones
importantes. La lista concreta de funciones está pendiente de definición;
no se debe tratar este documento como especificación cerrada.

La creación y aplicación de temas Waybar/Tinty seguirá siendo una de las
áreas previstas, no el único propósito de `aspire-tools`. El selector de
temas de Waybar ya implementado es independiente y se describe abajo.

Este documento sustituye a `09-aspire-bar.md`, eliminado el 2026-11-19
junto con `aspire-bar` y `aspire-bar-config`.

## Enfoque previsto

- TUI bajo demanda, escrita en Rust + Ratatui.
- Varias funciones organizadas en una herramienta con nombre `aspire-tools`.
- La automatización de temas y su aplicación en vivo siguen dentro del
  alcance previsto.
- La arquitectura, el catálogo de funciones y el flujo exacto se
  documentarán cuando se definan.

## Principios heredados de la familia

- Prefijo `aspire-`; la lógica en `aspire-core` (`.dots/aspire/core/`),
  no en la UI.
- Nada residente: cada herramienta se lanza bajo demanda y termina.
- Nada de colores fijos en lo que depende del tema: el color lo genera
  `aspire-core::theme_engine` desde el esquema Tinty activo
  (`~/.config/theme-engine/current/…`).
- Interfaz de la herramienta en inglés; el manual en español.

## Temas de Waybar — sistema actualmente implementado

La TUI `aspire-tools` sigue planificada; el selector y la activación de
temas de Waybar ya existen de forma independiente:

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

## aspire-battery — módulo de batería de la barra

`aspire-battery` es una TUI independiente (Rust + Ratatui) de batería y
perfiles. El clic del módulo `battery#bat1` ya no la abre: ahora abre el menú
Rofi de perfiles (`assets/rofi/applets/power/`), así que esta TUI queda como
elemento legacy, lanzable a mano.

- **Ubicación**: `~/.dots/aspire/aspire-battery/`.
- **Binario**: `~/.dots/bin/aspire-battery` (enlace en `~/.local/bin`, vía
  `build.sh aspire-battery`).
- **Lanzamiento manual**: `rio --app-id aspire-battery -e ~/.dots/bin/aspire-battery`.
- **Ventana**: regla flotante de `640×440` en `~/.config/mango/rule.toml`.
  No se desactiva el borde, así que se ve el borde de foco del compositor.
- **Contenido**: estado real de `/sys/class/power_supply/BAT*` (capacidad,
  `Charging`/`Discharging`/`Full`, indicador `⚡`), barra de progreso, flujo
  de energía (`AC conectado`/`desconectado`, **Entrada** y **Consumo** en W)
  y lista de perfiles de `powerprofilesctl`. Los iconos son Nerd Font v3 y
  acordes al estado: `󰂄` cargando, `󱟞` descargando, `󰂅` llena; perfiles
  `󰌪`/`󰑲`/`󰑣` (ahorro/equilibrado/rendimiento). La
  potencia sale de `power_now` o de `current_now × voltage_now`; si el
  adaptador no publica potencia, al cargar se usa la entrada a la batería
  con `~` como aproximación.
- **Interacción**: atajos vim `j`/`k` (o `l`/`h`, flechas y `Tab`/`Shift-Tab`)
  para moverse, `g`/`G` para el primero/último, `Enter`, `n` o `Space` para
  seleccionar y aplicar, `1/2/3` para aplicar un perfil directamente, `r`
  para refrescar y `q`/`Esc` para salir. `Esc` también cierra la ventana vía
  `close-tui.sh`.
- **Colores**: dinámicos de `~/.config/theme-engine/current/colors.css`; no
  hay hexadecimales fijos en la interfaz. La paleta se relee cada 2 segundos
  para seguir el tema aunque cambie con la ventana ya abierta.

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

- `aspire-themes` (GTK4): selector de temas completos con vista previa.
  Su relación con las funciones de temas de `aspire-tools` queda por definir.
- `aspire-menu` → menú "Menu Bar": ya invoca al selector de tema de
  Waybar (`actions/Style/MenuBar/selector.sh`). La TUI todavía no lo
  reemplaza ni lo integra.
- `07-theme-engine.md`: cómo se generan los archivos `current/`; el
  `colors.css.tpl` es el único template a tocar para dar más slots de
  color a waybar.
