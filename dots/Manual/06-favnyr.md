# 06 — favnyr (gestor de archivos principal)

`favnyr` es el **gestor de archivos principal** del dotfile. `yazi` queda
como gestor secundario en terminal para tareas rápidas. Favnyr es un
binario único en Rust (Slint), sin servicios ni procesos residentes.

---

## Qué es y estado actual

- Binario `/usr/bin/favnyr` (paquete `favnyr-bin`); se lanza bajo demanda.
- Interfaz en Slint: rápida, ligera, sin telemetría ni red.
- Vistas divididas (hasta 32), pestañas, grupos de pestañas y
  workspaces guardables.
- Favoritos compartidos entre workspaces.
- Terminal configurable; en este dotfile se usa **Rio** como terminal
  principal (`terminal = "rio"` en `config.toml`).
- Temas propios (TOML) con variantes clara/oscura; base Nord.
- Miniaturas: imágenes en Rust puro; vídeo/PDF vía `ffmpeg`/Poppler
  (opcionales).
- Configuración y datos en texto plano (TOML), rutas visibles en
  **Settings → Storage**.

Fuentes:
- Web: https://github.com/GlitchAwakened/Favnyr
- Docs instaladas: `/usr/share/doc/favnyr-bin/README.md`

---

## Instalación

```bash
# Arch / derivados
paru -S favnyr-bin   # o yay -S favnyr-bin
```

El binario queda en `/usr/bin/favnyr` y el lanzador en
`/usr/share/applications/favnyr.desktop`.

---

## Configuración

Archivo principal: `~/.config/favnyr/config.toml` (generado al primer
arranque). Ajustes clave de este dotfile:

```toml
language = "es"
terminal = "rio"          # terminal principal del dotfile
default_item_arrangement = "list"
default_preview_mode = true
confirm_permanent_delete = true
```

- `terminal`: comando usado para "Abrir terminal aquí". Debe apuntar a
  `rio` (principal) o, si se quiere, a `foot` (secundario).
- Workspaces/pestañas se guardan en `~/.local/share/favnyr/`.
- Temas personalizados: `~/.local/share/favnyr/themes/*.toml` (ver
  README instalado).
- Al aplicar una paleta, Aspire Core genera y selecciona
  `~/.local/share/favnyr/themes/aspire-core.toml` usando los colores Tinty
  activos. Ese archivo es administrado por Aspire Core; los cambios manuales
  se reemplazan en la siguiente aplicación de colores.
- Atajos reasignables desde Settings.

---

## Integración con el dotfile

- Lanzador: `favnyr` (o `favnyr <ruta>`).
- No hay bind fijo en Mango por defecto; se puede añadir en
  `~/.config/mango/bind.toml`, por ejemplo:
  ```toml
  "SUPER+e" = "spawn,favnyr"
  ```
- Para abrir carpetas desde el menú o scripts:
  ```bash
  favnyr ~/.config
  favnyr ~/.dots
  ```

---

## Relación con yazi

| Caso | Herramienta |
|---|---|
| Gestión diaria, vistas múltiples, workspaces | **favnyr** (principal) |
| Tareas rápidas en terminal, vista previa, plugins | **yazi** (secundario) |

Yazi sigue disponible en `~/.config/yazi/` y se lanza con `yazi`.

---

## Notas

- Favnyr no hace peticiones de red ni telemetría.
- Vídeo/PDF requieren `ffmpeg` y `poppler-utils` (opcionales).
- Compresión/extraacción avanzada requiere `7zz`/`7z`.
- No reutilizar instrucciones del gestor anterior (aspire-files); favnyr
  es independiente.
