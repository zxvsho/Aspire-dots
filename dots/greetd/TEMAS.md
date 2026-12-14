# Temas de aspire-greeter

`aspire-greeter` usa la paleta activa de Aspire:

| Parte del login | Color del tema |
|---|---|
| Fondo | `background` |
| Texto, candado y cursor | `foreground` |
| Borde del campo, botones enfocados y teclas F | `selected` |
| Texto seleccionado | `selectedtext` |
| Degradado del logo | `active` → `foreground` → `selected` |

Para configurar la sincronización, ejecuta desde la cuenta cuyo tema
quieres mostrar:

```sh
sudo ~/.dots/greetd/activate.sh --wayland
```

`aspire-greeter-palette.path` detecta cambios en `~/.config/theme-engine/`.
El servicio lee `current/colors.rasi` como esa cuenta y publica solo los
cinco colores en `/var/cache/aspire-greeter-palette/colors.json`. El login
los carga al abrir. Si no hay una paleta válida, usa los colores de respaldo.
El tema de las consolas de texto se configura por separado.

El diseño se puede ajustar en [`wayland-greeter.css`](wayland-greeter.css).
Consulta el [manual de greetd](../Manual/15-greetd.md) para ver los atajos y
las opciones de recuperación.
