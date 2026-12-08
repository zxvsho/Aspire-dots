# 15 — greetd: login Aspire Retro 82

Aspire Dots instala un greeter **Wayland** para `greetd`, con una vista
independiente en cada monitor. Si el login gráfico falla, puedes entrar
manualmente en la consola estándar de **Ctrl+Alt+F2** o **Ctrl+Alt+F3**.

## Qué se instala

| Componente | Ruta / fuente |
|---|---|
| `greetd` | paquete `greetd`, `/etc/greetd/config.toml`, `/etc/pam.d/greetd` |
| Login Wayland | `/usr/local/bin/aspire-greeter`; fuentes `wayland-*` bajo `.dots/greetd/` |
| Logo Wayland | `.dots/assets/aspire-logo.txt`, con el dibujo original de 43×6 |
| Consola estándar | `getty@tty2.service` y `getty@tty3.service`, accesibles con Ctrl+Alt+F2/F3 |
| Paleta de consola | `/usr/local/bin/aspire-console-palette`, aplicada a tty1-tty3 (no cambia el tema Wayland) |

Wayland amplía los caracteres del logo original `.dots/assets/aspire-logo.txt`
sin alterar el dibujo de `.dots/assets/logs/aspire-logo.lua`. El degradado
Retro 82 se anima en diagonal por encima del dibujo, a 20 FPS.

## Tema: Retro 82

Para cambiar los colores o guardar otras variantes, consulta
[Temas del login Aspire](../greetd/TEMAS.md).

- Fondo azul marino `#00172E`.
- Texto y contraseña en crema `#F6DCAC`.
- Teclas de función en ámbar `#FAA968`; logo con transición de turquesa a ámbar.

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
   el greeter termina. Ante un fallo del greeter, la consola estándar
   queda disponible en tty2 y tty3.

## Instalar (requiere polkit/sudo)

`./install.sh` del repositorio Aspire Dots instala las dependencias y habilita
`greetd` y las consolas de tty2 y tty3.

Para actualizar el login Wayland en un sistema que ya usa Aspire:

```sh
sudo ~/.dots/greetd/activate.sh --wayland
```

Las actualizaciones del tema se ven al volver al login. Si la instalación
cambia por primera vez el comando de `greetd`, reinicia para cargarlo.

### Varios monitores

En Wayland, cada pantalla usa su propia superficie y resolución: el logo y
el campo se centran localmente y la barra queda dentro del borde inferior de
cada salida. Se comparte un único inicio de sesión entre ambas pantallas.
La configuración de MangoWM del usuario se carga después de autenticar.

## Recuperación

Pulsa **Ctrl+Alt+F2** o **Ctrl+Alt+F3**, inicia sesión con tu usuario y
contraseña y ejecuta `mango` para arrancar el escritorio manualmente. Puedes
volver al VT del login gráfico con **Ctrl+Alt+F1**.

La instalación conserva la configuración inicial de `greetd` en
`/etc/greetd/config.toml.bak-before-aspire` si aún no existe esa copia.

## Seguridad

- `greetd` corre el greeter como `greeter`, no como root. `greetd` arranca la
  sesión tras PAM; no se relaja autenticación.
- Rutas absolutas. `/etc/greetd` y `/usr/local/bin` son
  root-owned.
- No se ejecuta nada procedente del logo ni de `config`; el logo es texto.
- Las acciones de energía usan `systemctl` y los permisos de la sesión.
