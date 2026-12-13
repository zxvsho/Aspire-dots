# Límite de carga de la batería Acer

## Activar el 80 % o volver al 100 %

- **Aspire Menu:** `Super+Espacio` → **Tools → Límite de carga**.
  La entrada aparece si el controlador Acer está activo y no lo omitiste en
  el instalador.
- **Aspire Tools:** ejecuta `aspire-tools` en una terminal y elige
  **Límite de carga de batería**.
- **Directo:** `bash "$HOME/.dots/scripts/rofi/applets/battery-limit.sh"`.

El menú y Aspire Tools abren el mismo selector Rofi, que muestra el estado real
del controlador. El tema está en `~/.config/rofi/extra/battery-limit/style.rasi`
y usa la paleta activa del theme-engine y la fuente común de Rofi.
Elige **Activar límite al 80 %** o **Desactivar límite (100 %)**. Si aparece
Polkit, autoriza el cambio. `Esc` cancela sin modificar nada.

Si la batería ya supera el 80 %, el límite detiene la carga; no reduce el
porcentaje de inmediato.

## Instalar el controlador

En un Acer con el WMI compatible, `./install.sh` ofrece instalar el controlador.
La respuesta predeterminada es **No**. También puedes elegirlo de forma explícita:

```bash
./install.sh --with-acer-battery      # Incluye el controlador
./install.sh --without-acer-battery   # Lo omite y no pregunta
```

La opción instala [`acer-wmi-battery`](https://github.com/frederik-h/acer-wmi-battery)
con DKMS y los headers de los kernels instalados. El límite se activa por
separado desde Rofi. El controlador se carga al arrancar.

En el Aspire A515-57-58LL, el controlador usa `health_mode=1` para el 80 %
y `health_mode=0` para el 100 %. Si Linux no expone un control válido, el
selector muestra un aviso. Consulta la
[guía de compatibilidad de Acer](https://maniacx.github.io/Battery-Health-Charging/device-compatibility/acer)
para otros modelos.

## Verificar después de actualizar el kernel

DKMS recompila el módulo para los kernels nuevos con headers instalados. Tras
arrancar el kernel nuevo, comprueba el controlador y el límite por separado:

```bash
dkms status -m acer-wmi-battery -k "$(uname -r)"
bash "$HOME/.dots/scripts/rofi/applets/battery-limit.sh" status
```

El primer comando debe indicar `installed`. El segundo debe mostrar
**Límite activo: 80 %** si ese es el ajuste elegido. Si el primero no muestra
el módulo, verifica que estén instalados los headers del kernel en uso:
`linux-zen-headers` para Zen o `linux-headers` para el kernel estándar de Arch.
