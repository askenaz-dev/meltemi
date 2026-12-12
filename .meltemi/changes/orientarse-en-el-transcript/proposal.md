# orientarse-en-el-transcript

> Vía rápida: solo cliente, dos gestos de navegación dentro de una
> conversación. Nace de la segunda lectura de Orca
> (`docs/research/comparativo-orca-2026-12-11.md`, brecha TR-1). Paraguas:
> `segunda-lectura-de-orca`. Depende de `herramientas-a-la-vista`.

## Why

`buscar-y-leer` propone buscar **entre** sesiones. Dentro de una, no hay nada:
quien quiere volver a «donde le pedí que cambiara el nombre» o a «la petición
de permiso de hace un rato» desplaza a mano por un transcript que puede medir
cientos de filas. Orca tiene búsqueda en el chat y un riel para saltar entre
las instrucciones del usuario.

Son dos gestos baratos, y los dos sirven a lo que Meltemi quiere que la
persona haga: revisar lo que el agente hizo, no confiar a ciegas.

## What Changes

- **Buscar en la conversación**: el atajo de búsqueda, con el foco en una
  sesión, abre una barra que encuentra texto en mensajes, pensamiento y
  títulos de herramienta; dice «3 de 12», recorre las coincidencias adelante y
  atrás, y al cerrar devuelve el foco a donde estaba. Cubre también lo que la
  ventana del transcript aún no cargó.
- **Saltar entre instrucciones**: un atajo lleva a la instrucción anterior o
  siguiente del usuario, y otro a la última petición de permiso o pregunta del
  agente.
- **Lo mismo en la TUI**: búsqueda en el drill-in de la sesión y las dos
  teclas de salto, con sus gemelos en la ayuda.

## Diseño

- La barra de búsqueda no tapa la coincidencia enfocada ni el compositor.
- Sin resultados, lo dice con palabras; no deja la barra en blanco.
- La coincidencia activa se distingue por forma además de por color.
- Los atajos se listan en la ayuda y no pisan los del sistema ni los de la
  tecnología de asistencia.
- Saltar no anima el desplazamiento con movimiento reducido activo.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `gui-shell` y `tui-shell`: + buscar dentro de la conversación y saltar entre
  instrucciones.

## Impact

- Archivos: `desktop/ui/src/lib/views/SessionDetail.svelte`,
  `conversation.ts`, `tui/src/shell/`, la ayuda de atajos.
- Cero dependencias, cero RPC: lee el registro por el método que ya existe.
- Riesgo: buscar en un transcript enorme y congelar la vista. La búsqueda
  trabaja por tramos y se puede cancelar.

## Fuera de alcance

- Buscar entre sesiones y la paleta unificada: `buscar-y-leer`.
- Un riel visual permanente junto al transcript: los saltos son por teclado;
  si se pide el riel, es otra change.
- Buscar con expresiones regulares.
