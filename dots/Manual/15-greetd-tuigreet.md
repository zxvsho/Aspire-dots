# 15 — greetd: login Aspire Retro 82

Aspire Dots instala un greeter **Wayland** para `greetd`, con una vista
independiente en cada monitor. El `tuigreet` parcheado queda como respaldo si
no se puede arrancar la vista gráfica.

## Qué se instala

| Componente | Ruta / fuente |
|---|---|
| `greetd` | paquete `greetd`, `/etc/greetd/config.toml`, `/etc/pam.d/greetd` |
| Login Wayland | `/usr/local/bin/aspire-greeter`; fuentes `wayland-*` bajo `.dots/greetd/` |
| `tuigreet` | `/usr/local/bin/tuigreet-aspire-bin`, compilado desde el parche |
| Lanzador | `/usr/local/bin/tuigreet-aspire`; fuente `.dots/greetd/tuigreet-aspire-launch.sh` |
| Configuración | `/etc/tuigreet/config.toml`; `activate.sh` incorpora el logo en `display.greeting` |
| Logo Wayland | `.dots/assets/aspire-logo.txt`, con el dibujo original de 43×6 |
| Logo de respaldo TTY | `/etc/greetd/aspire-logo-large.txt`, ampliación de 64×9 |
| Parche | `.dots/greetd/tuigreet-aspire.patch` |
| Fuente de consola | `default8x16` con un glifo adicional para el candado |

Wayland amplía los caracteres del logo original `.dots/assets/aspire-logo.txt`
sin alterar el dibujo de `.dots/assets/logs/aspire-logo.lua`. El degradado
Retro 82 se anima en diagonal por encima del dibujo, a 20 FPS.

## Tema: Retro 82

Para cambiar los colores o guardar otras variantes, consulta
[Temas del login Aspire](../greetd/TEMAS.md).

- Fondo azul marino `#00172E`.
- Texto y contraseña en crema `#F6DCAC`.
- Teclas de función en ámbar `#FAA968`; logo con transición de turquesa a ámbar.

**En el respaldo TTY**, el logo se renderiza por celda. Cada celda imprimible recorre
una rampa de **8 pasos** `#8CBFB8 → #FAA968` en diagonal. No usa animaciones
de fondo ni programas externos. Se reservan palette slots 8–15 del Linux
console; slots 0/4 son fondo/acento; slot 7 es foreground. La TTY solo tiene
**16 colores**, así que la animación usa esos tonos a **20 FPS**.

El logo queda centrado sobre el **recuadro de contraseña**, con un único
borde ámbar. En Wayland, una separación de 10 píxeles lógicos deja espacio
entre el candado de la fuente y el campo de entrada. El cursor `_` alterna
cada 800 ms y la contraseña se enmascara con `•`. Los mensajes de PAM y los
nombres de otros campos, como un código de verificación, siguen visibles.
**Num Lock** se activa al abrir el login. En Wayland, el teclado numérico
sigue escribiendo dígitos aunque un teclado pierda el estado de Bloq Num.
Este ajuste solo afecta al login.

## Botones discretos inferiores + teclas F

Los botones de la barra inferior se pueden usar con el teclado o el ratón en Wayland.

| Botón | Tecla | Acción |
|---|---|---|
| `F2 usuario` | **F2** | Menú de usuario. |
| `F3 sesión` | **F3** | Menú de sesión Wayland/X11. |
| `F5 comando` | **F5** | Editar el comando de esta sesión. |
| `F9 apagar` | **F9** | Apagar. |
| `F10 reiniciar` | **F10** | Reiniciar. |
| `F12 energía` | **F12** | Abrir el menú de energía. |

**F12** abre el menú de energía. Para iniciar un comando con **F5**, usa
`Ctrl+U` si quieres borrar el valor anterior, escribe el comando, pulsa
`Enter` y después autentícate. Se inicia como tu usuario y solo para esa
sesión. `Esc` cancela la edición y **F3** permite volver a elegir un entorno.

Sesión por defecto `mango`. Se buscan `/usr/share/wayland-sessions` y
`/usr/share/xsessions`. Se recuerda el último usuario y la sesión elegida
para ese usuario. El comando escrito con F5 solo dura ese inicio de sesión.

## Cómo funciona

1. `greetd` lanza `/usr/local/bin/aspire-greeter` como usuario `greeter`.
2. El lanzador abre una instancia de MangoWM con configuración dedicada. La
   aplicación dibuja el login por separado en cada salida.
3. `greetd` valida el acceso mediante PAM e inicia la sesión elegida cuando
   el greeter termina. Si Wayland no arranca, el lanzador vuelve a `tuigreet`.

## Instalar (requiere polkit/sudo)

`./install.sh` del repositorio Aspire Dots instala las dependencias, compila el
greeter y habilita `greetd` para el siguiente arranque.

Para actualizar el login Wayland en un sistema que ya usa Aspire:

```sh
sudo ~/.dots/greetd/activate.sh --wayland
```

El cambio del lanzador se aplica la próxima vez que arranque `greetd`.
Para actualizar el tema y recompilar también el respaldo TTY:

```sh
binario="$(~/.dots/greetd/build.sh)"
sudo ~/.dots/greetd/activate.sh --theme-only "$binario"
```

La actualización guarda los archivos anteriores bajo
`/etc/greetd/aspire-theme-backup.*` y no reinicia la sesión.

## Probar el respaldo sin activar

```sh
# Renderizar sin greetd real; el mock no ejecuta acciones de energía.
config="$(mktemp)"
~/.dots/greetd/activate.sh --print-config > "$config"
/usr/local/bin/tuigreet-aspire-bin --mock --user-menu --user "$USER" --cmd mango --config "$config"
rm -- "$config"
```

El mock no usa `GREETD_SOCK`. En Kitty con la Nerd Font del dotfile, el
candado es un glifo monocromo. La fuente de consola contiene la misma silueta
en un mapa de 8×16 píxeles y se carga al arrancar `greetd`.

### Varios monitores

En Wayland, cada pantalla usa su propia superficie y resolución: el logo y
el campo se centran localmente y la barra queda dentro del borde inferior de
cada salida. Se comparte un único inicio de sesión entre ambas pantallas.
La configuración de MangoWM del usuario se carga después de autenticar.
Si se usa el respaldo de consola, las pantallas comparten una sola cuadrícula.

## Recuperación

**Ctrl+Alt+F2** permite entrar en otra consola si el greeter no está disponible.
La actualización Wayland guarda el lanzador anterior en
`/etc/greetd/config.toml.before-wayland.*`. La instalación completa conserva
la configuración inicial en `/etc/greetd/config.toml.bak-before-aspire`.

## Seguridad

- `greetd` corre el greeter como `greeter`, no como root. `greetd` arranca la
  sesión tras PAM; no se relaja autenticación.
- Rutas absolutas. `/etc/greetd`, `/etc/tuigreet`, `/usr/local/bin` son
  root-owned.
- No se ejecuta nada procedente del logo ni de `config`; el logo es texto.
- Las acciones de energía usan `systemctl` y los permisos de la sesión.
