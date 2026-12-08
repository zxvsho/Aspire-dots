# Temas del login Aspire

El login habitual de Aspire usa **GTK 4 sobre Wayland**: MangoWM le da una
superficie a cada monitor y `greetd` autentica mediante PAM. **Tuigreet**
es el respaldo de consola si el login Wayland no puede arrancar. Cada vista
tiene su propio tema.

## Cambiar Retro 82 o crear una variante

Edita [`wayland-greeter.css`](wayland-greeter.css) dentro de `~/.dots/greetd`.

| Color | Valor de Retro 82 | Dónde cambiarlo |
|---|---|---|
| Fondo | `#00172E` | `background` de `window` |
| Texto y candado | `#F6DCAC` | `color` de `window`, del campo y de los botones |
| Borde del campo y botones enfocados | `#FAA968` | `border` de `.prompt` y `border-color` de los botones |

Por ejemplo, cambia `background: #00172e;` por `background: #101522;`
para probar otro azul oscuro sin cambiar el resto. Si también quieres
recolorear el degradado del logo, edita los ocho valores de `LOGO_COLORS`
en [`wayland-greeter.py`](wayland-greeter.py). En ese mismo archivo, el
`foreground` de `caption.set_markup` controla el acento de las teclas F y
`cr.set_source_rgb` en `draw_caret` controla el cursor `_` (RGB de 0 a 1).

Para guardar varias variantes, haz una copia del CSS con un nombre
distinto, por ejemplo `wayland-medianoche.css`. Copia sobre
`wayland-greeter.css` la variante que quieras activar. Si una variante
también cambia los colores definidos en Python, guarda una copia de ese
archivo junto con su CSS.

Aplica los cambios con:

```sh
sudo ~/.dots/greetd/activate.sh --wayland
```

Verás los colores al volver al login. Si la sesión ya usa el greeter Wayland,
puedes cerrar sesión y volver a entrar sin reiniciar. Conserva tus cambios
en `~/.dots/greetd`, que es de donde el instalador copia el tema.

## Cambiar también el respaldo de consola

- [`tuigreet-config.toml`](tuigreet-config.toml): la sección `[theme]`
  asigna los colores de terminal a cada elemento.
- [`tuigreet-aspire-launch.sh`](tuigreet-aspire-launch.sh): los `printf`
  que empiezan con `\033]P` asignan valores RGB a la paleta de la consola.
  Retro 82 usa la posición `0` para el fondo, `4` para el acento,
  `7` para el texto y `8`–`f` para el degradado.

Si solo editaste estos colores, puedes aplicar el tema sin recompilar:

```sh
sudo ~/.dots/greetd/activate.sh --theme-only
```

Consulta el [capítulo del login en el Manual](../Manual/15-greetd-tuigreet.md)
para ver los atajos y las opciones de recuperación.
