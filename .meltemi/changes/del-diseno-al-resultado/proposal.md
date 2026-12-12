# del-diseno-al-resultado

> Vía completa: cierra el bucle de la familia. Paraguas:
> `la-familia-como-plataforma` (F8). Depende de `diagramas-a-la-vista` y de
> `perfil-en-todo-el-metodo`; se apoya en `turno-que-se-resume` para el recibo.

## Why

La promesa de la familia, en palabras de Forge: diseñar algo en Diagrams,
trabajarlo con el agente del equipo y **volver al resultado** desde el IDE.
Las dos primeras mitades existen. La tercera, a medias:

- **Capturar es a mano.** Para que una sesión deje registrado el diagrama que
  produjo, alguien abre el panel, escribe archivo, diagrama y revisión, y
  pulsa. Si se olvida, la sesión terminó y el vínculo no existe.
- **Una change no conoce su diagrama.** La propuesta, el design y las tareas
  son texto. Si hay un diagrama detrás, no hay forma de decirlo, ni de que el
  método lo lleve.
- **No hay camino de vuelta.** Desde una sesión se llega a su dibujo, si se
  capturó. Desde un diagrama no se llega a nada: no se sabe qué sesiones lo
  tocaron, con qué perfil, ni en qué change.

Sin esto el bucle es una línea. Con esto, cada resultado se puede explicar:
este diagrama cambió así, en esta sesión, con este perfil, por esta change, y
estas personas aprobaron estos permisos.

## What Changes

- **Captura al terminar**: cuando el agente validó y previsualizó una revisión
  de un diagrama durante la sesión, el IDE la captura al cerrar el turno
  final, sin gesto. Queda en el registro con su hash. La captura a mano sigue
  ahí para corregir o añadir.
- **Una change nombra su diagrama**: los artefactos de una change pueden
  referir un `.meltemi` del proyecto y su revisión. El motor valida que la
  referencia exista, y el método la lleva como dibujo de entrada al proponer,
  planificar e implementar.
- **El diagrama en la navegación del método**: la vista de una change enseña
  su diagrama, y el del resultado cuando hay uno, con el antes y el después.
- **De la sesión al diseño**: el recibo de la sesión dice el perfil, el dibujo
  del que partió y el que dejó, cada uno con su enlace.
- **Del diseño a las sesiones**: desde un diagrama, la lista de sesiones que
  lo leyeron o lo cambiaron, con su perfil, su change y su fecha. La compone
  el daemon desde su registro.
- **El recorrido, medido**: de punta a punta con el agente simulado en CI, y
  con un agente real en una corrida manual con su informe.

## Diseño

- Lo capturado solo se distingue de lo capturado a mano por palabra.
- La lista de sesiones de un diagrama es una tabla ordenable, con sus
  encabezados anunciados; cada fila lleva a su sesión y vuelve conservando el
  sitio.
- El diagrama de una change es una imagen con texto alternativo; nunca es el
  único portador de lo que la change dice.
- Si la revisión referida ya no existe, se dice con su remedio; la vista no
  queda en blanco.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `forge-sessions`: + la captura al terminar.
- `artifact-format` y `spec-engine`: + la referencia a un diagrama en los
  artefactos de una change, validada.
- `method-navigation`: + el diagrama de una change.
- `session-history`: + las sesiones de un diagrama, por contrato.
- `gui-shell`, `tui-shell` y `cli-contract`: + las vistas y el verbo.

## Impact

- Archivos: `core/meltemid/src/{forge,acp,navigate}.rs`,
  `core/meltemi-spec/` (la referencia en los artefactos),
  `proto/schemas/v1`, `tui/`,
  `desktop/ui/src/lib/views/{SessionDetail,Project}.svelte`,
  `core/mock-agent/` (un guion con diagrama), `docs/`.
- Cero dependencias nuevas.
- Depende de Forge para saber cuándo hay una revisión lista para capturar
  (bloque 11 del paraguas).
- Riesgo: capturar algo que la persona no quería registrar. Solo se captura lo
  que el agente validó en esa sesión; el registro dice que fue automático; y
  de un dibujo de una cuenta privada queda la referencia y el hash, no el
  contenido.

## Fuera de alcance

- Generar el diagrama desde la spec, o la spec desde el diagrama.
- Versiones y colaboración en el servicio de Diagrams.
- Un grafo de todo el proyecto: la ida y vuelta es entre sesión, change y
  diagrama.
