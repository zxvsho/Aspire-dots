# Aspire Menu: añade tus propios niveles

Abre el menú con **Super+Espacio**. Muévete con las flechas o el ratón,
pulsa `Enter` para abrir una entrada y `Esc` para volver o salir. Puedes
escribir para buscar.

## Qué archivo editar

| Dónde estás trabajando | Archivo |
|---|---|
| En tu sesión actual | `~/.dots/aspire/aspire-menu/menu.toml` |
| En el repositorio | `dots/aspire/aspire-menu/menu.toml` |

El menú lee el TOML cada vez que se abre. Editarlo **no requiere recompilar**.
`~/.config/rofi-menu/menu.toml` es solo un enlace de compatibilidad a
`~/.dots/aspire/aspire-menu/menu.toml`; no necesitas editar una segunda
copia. `ASPIRE_MENU_CONFIG` permite usar otro TOML.

## Añadir una entrada que ejecuta un comando

1. Busca el nivel que quieres editar, por ejemplo `[levels.tools]`.
2. Dentro de su lista `items = [...]`, añade esta fila:

   ```toml
   { type = "action", label = "Mi nota", action = "mi_nota" },
   ```

3. Dentro del bloque `[actions]` que ya existe, añade el comando:

   ```toml
   mi_nota = { type = "spawn", cmd = 'notify-send "Hola desde Aspire"' }
   ```

`label` es lo que se ve. `action` coincide con la clave de `[actions]`.
Puedes añadir `icon = "󰆧"` si quieres un icono.

## Crear un nivel propio

Añade una entrada de tipo `submenu` en la lista `items` del nivel padre.
Por ejemplo, para que **Mis herramientas** aparezca dentro de **Tools**:

```toml
{ type = "submenu", label = "Mis herramientas", target = "mis_herramientas" },
```

Luego crea la sección **antes de `[actions]`**. Puedes reutilizar la acción
`mi_nota` del ejemplo anterior o dejar `items = []` para llenarlo después.

```toml
[levels.mis_herramientas]
prompt = "Mis herramientas"
parent = "tools"
items = [
  { type = "action", label = "Mi nota", action = "mi_nota" },
]
```

`target` identifica el nivel que se abre; `prompt` es su título. El orden de
las filas en `items` es el orden en pantalla. No dupliques `[actions]` ni
conectes un submenú de vuelta a un antepasado: `Esc` ya vuelve al nivel anterior.

## Comprobar antes de abrir

```bash
aspire-menu --check
```

Para revisar una copia del repositorio sin que sea la configuración activa:

```bash
aspire-menu --check dots/aspire/aspire-menu/menu.toml
```

El comprobador señala errores de TOML, acciones o destinos que faltan y ciclos
entre niveles. No ejecuta los comandos.

## Dónde va cada cosa

| Nivel | Contenido actual |
|---|---|
| `root` | Acceso a Apps y a las categorías principales |
| `settings` | Monitores, teclado, Bluetooth y red |
| `style` | Fondo, Tinty, lanzador, menú de energía, barra, fuentes y ajustes personalizados |
| `utils` | Capturas, portapapeles, color, calculadora, emoji y luz nocturna |
| `tools` | Accesos directos: **Límite de carga** y **Cámara** (bloquear/desbloquear) |
| `install`, `remove`, `update`, `extras`, `system` | Gestión de software, extras y sesión |

Para los scripts existentes, sigue el valor de `cmd` en `[actions]`. Los
scripts propios del menú están en `~/.dots/aspire/aspire-menu/actions/`.
Si modificas el código Rust, `cd ~/.dots && ./build.sh aspire-menu` vuelve
a compilar e instalar el binario.
