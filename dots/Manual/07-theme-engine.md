# 07 — API de Wallhaven para Loom

Esta página conserva únicamente la referencia de la API de Wallhaven para una
futura integración de Loom. La fuente oficial es
[Wallhaven API Documentation](https://wallhaven.cc/help/api).

## Búsqueda

```text
GET https://wallhaven.cc/api/v1/search
```

La búsqueda acepta, entre otros, estos parámetros:

| Parámetro | Uso |
|---|---|
| `q` | Texto, tags y operadores de búsqueda. |
| `categories` | Tres indicadores para General, Anime y People. |
| `purity` | Indicadores para SFW, Sketchy y NSFW. |
| `sorting` | `date_added`, `relevance`, `random`, `views`, `favorites` o `toplist`. |
| `topRange` | Intervalo temporal de una búsqueda `toplist`. |
| `atleast` | Resolución mínima, por ejemplo `1920x1080`. |
| `ratios` | Relación de aspecto, por ejemplo `16x9`. |
| `seed` | Semilla para conservar una búsqueda aleatoria reproducible. |
| `page` | Página de resultados solicitada. |

`categories` y `purity` son cadenas de tres indicadores `0`/`1`; conserva el
orden y las opciones definidos por la documentación oficial. La respuesta
incluye resultados paginados; la API devuelve hasta 24 elementos por página.

## Autenticación y límites

La clave se envía en el encabezado `X-API-Key`. Wallhaven requiere una clave
para búsquedas NSFW. No incluyas la clave en el código ni en los logs.

La API documenta un límite de 45 solicitudes por minuto. La futura integración
debe tratar explícitamente las respuestas de límite excedido y evitar lanzar
búsquedas redundantes mientras el usuario escribe.

Aspire BG ya guarda la configuración de Wallhaven en
`~/.config/aspire-bg/config.ini`, bajo `[wallhaven]`, con el campo `api_key`.
Loom debe reutilizar esa configuración cuando exista; no debe duplicar ni
sobrescribir la clave personal.
