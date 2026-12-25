# bifurcar-y-traspasar

> Vía completa: dos formas nuevas de abrir una sesión a partir de otra, por
> contrato y en las tres superficies (§4). Nace de la segunda lectura de Orca
> (`docs/research/comparativo-orca-2026-12-11.md`, brecha SE-1). Paraguas:
> `segunda-lectura-de-orca`. Depende de `volver-a-este-turno`.

## Why

Hoy una sesión se reanuda o se abandona. Faltan los dos gestos intermedios
que quien trabaja con agentes hace a diario:

- **Probar otro camino sin perder este.** «Desde aquí, inténtalo de la otra
  forma» hoy significa redirigir el turno y perder la rama que iba bien, o
  empezar de cero y volver a explicar todo.
- **Cambiar de agente a mitad de trabajo.** El agente se quedó sin cuota, se
  atascó, o la tarea pide otro modelo. Hoy se abre una sesión nueva con otro
  agente y se le cuenta, a mano, lo que el anterior ya sabía.

Orca bifurca desde cualquier respuesta y traspasa a otro agente con una
instantánea del transcript. El traspaso es, además, la frase de la marca
hecha gesto: un rumbo, muchas velas. Un plano de control que no ata a ningún
proveedor debería ser el mejor sitio del mundo para cambiar de vela.

## What Changes

- **Medir antes de prometer**: qué ofrece hoy cada agente de la flota para
  abrir una conversación desde un punto de otra, contra el crate de ACP
  pineado. La tabla va a la documentación con su fecha.
- **Bifurcar desde un turno**: abre una sesión nueva que parte de ese punto.
  Donde el agente lo ofrece por ACP, con su contexto real; donde no, se dice
  con palabras y se ofrece la alternativa honesta: una sesión nueva con el
  informe de traspaso. En una calle gestionada, la bifurcación parte del punto
  de restauración de ese turno y vive en su propia calle.
- **Traspasar a otro agente**: abre una sesión con otro agente de la flota y
  le entrega un **informe de traspaso** compuesto del registro: la
  instrucción original, las decisiones de la persona, los archivos cambiados,
  las preguntas abiertas y dónde está el transcript. Lo compone el daemon y
  cuenta hechos; la persona lo ve y lo edita antes de enviarlo.
- **La genealogía queda escrita**: cada sesión nacida de otra dice de cuál y
  de qué turno, en sus metadatos y en las tres superficies.
- **Paridad**: acción en el turno (escritorio), tecla (TUI), y `meltemi fork`
  y `meltemi handoff` en el CLI.

## Diseño

- Bifurcar y traspasar viven en el menú del turno, no como botones siempre
  visibles: un solo botón sólido por zona.
- El informe de traspaso se muestra entero y editable antes de enviar; nada se
  envía solo.
- Cuando el agente no puede bifurcar de verdad, el control no desaparece:
  explica por qué y qué se ofrece en su lugar.
- La sesión hija muestra su origen como enlace a la sesión y al turno.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `session-history`: + requisito «Una sesión puede nacer de un turno de otra,
  y lo dice».
- `acp-session`: + la bifurcación negociada por capacidad, con degradación
  honesta.
- `gui-shell`, `tui-shell` y `cli-contract`: + las acciones y los verbos.

## Impact

- Archivos: `core/meltemid/` (sesiones, registro), `proto/schemas/v1`,
  `core/meltemi-adapters/` si los adaptadores propios pueden ofrecerlo,
  `tui/`, `desktop/ui/src/lib/views/SessionDetail.svelte`, `docs/agentes.md`.
- Cero dependencias nuevas.
- Riesgo: prometer una bifurcación que es solo un resumen. La interfaz dice
  cuál de las dos cosas ocurrió, con palabras distintas.
- Riesgo: un informe de traspaso con texto del agente sin sanear. Se compone
  con las mismas reglas de saneado que ya usa el aprobador.

## Fuera de alcance

- Que el informe lo escriba un modelo: cuenta hechos del registro. Pedirle al
  agente saliente un resumen es una instrucción que la persona puede enviar.
- Chat lateral sobre la misma sesión.
- Leer los transcripts privados que cada agente guarda en disco (§2).
- Fusionar dos ramas de conversación.

## Lo que `conversacion-que-continua` toma de este cambio

Nota del 24 de diciembre de 2026. `conversacion-que-continua` (D9) trajo al frente el informe de
traspaso, para continuar una conversación cuyo agente no carga su sesión: el compositor del daemon
(`conversation/handoff-report`, acotado a 200 líneas y 16 KiB, saneado como en el aprobador), el
campo `handoff` de `session/direct`, la disposición `handed_off` y su continuidad en
`session_started`. Lo usa solo para el mismo agente y la misma configuración. Este cambio conserva
bifurcar desde un turno, traspasar a otro agente y la genealogía, y reutiliza ese compositor. En el
escritorio el informe se lee y edita en un diálogo hasta que exista el panel lateral de
`paneles-a-un-gesto`; «Continuar en una conversación nueva…», cuando la configuración ya no existe,
abre hoy una conversación nueva con el informe en el campo, y será el traspaso de este cambio.
