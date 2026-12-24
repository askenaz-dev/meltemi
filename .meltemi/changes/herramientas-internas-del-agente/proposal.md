# herramientas-internas-del-agente

> Vía completa: es pequeño, pero cambia lo que se concede sin preguntar, y por eso
> lleva revisión independiente antes de encenderse. Nace del cierre de
> `permisos-sin-ruido` (`docs/qa/2026-12-19-permisos-sin-ruido-smoke.md`,
> «Encontrado y no corregido aquí»). No enmienda la constitución. Modifica dos
> requisitos de `permission-rules` que `modo-sin-preguntas` también toca: el que
> se archive segundo copia el texto del primero.

## Why

En la sesión real del 19 de diciembre, con Claude Code 2.1.336, el agente usó
`ToolSearch` y Meltemi preguntó. Fue una de las cuatro decisiones que la persona
tomó en tres instrucciones. `ToolSearch` busca entre las herramientas del propio
CLI y carga su descripción. No lee ni escribe un archivo del proyecto, no ejecuta
nada y no sale a la red.

Pregunta por cómo está hecho el motor, y cada pieza hace lo correcto:

- El adaptador de Claude clasifica por nombre las herramientas que conoce. La que
  no está en su tabla viaja como `other`
  (`core/meltemi-adapters/src/claude/mapping.rs:552-561`).
- Ningún modo concede `other`. Los modos conceden por lista y esa clase no está
  (`core/meltemid/src/governance.rs:295-312`).
- Para `other` no se ofrece regla. Una regla sobre la clase alcanzaría a todas las
  demás herramientas sin clasificar, que son todas las de MCP
  (`core/meltemid/src/offers.rs:97-101`).

El resultado es una pregunta que vuelve cada vez y que la persona no puede
apagar. Gasta la atención que hace falta para el comando que sí importa.

Lo que la clase `other` protege es real: ahí están las herramientas MCP, lanzar
un subagente y cargar una skill. El remedio no es abrir `other`. Es sacar de ella
lo que no es aquello de lo que protege.

## What Changes

- **Una herramienta interna del agente no pregunta.** Pasa en todos los modos
  salvo «Pregunta todo», y el registro dice que pasó por ser interna.
- **Interna es una definición, no una impresión.** No lee ni escribe archivos del
  usuario, no ejecuta comandos, no sale a la red y no cambia lo que el agente tiene
  permitido. Solo organiza el trabajo del propio CLI.
- **Lo afirma el adaptador, por lista cerrada.** Cada adaptador de Meltemi lleva
  la lista de su CLI, con el nombre exacto de cada herramienta. No hay patrones, y
  nada que el agente diga de sí mismo cuenta.
- **Viaja como una marca en la petición**, junto a la clase, que no cambia. El
  daemon la honra solo si la sesión la pilota un adaptador que viaja con Meltemi,
  y solo si la petición no trae comando ni ruta.
- **Lo que parece interno y no lo es sigue preguntando**: lanzar un subagente,
  cargar una skill, toda herramienta MCP, las preguntas del agente a la persona y
  cualquier herramienta que el adaptador no conozca.
- **Se puede apagar.** `[permissions] internal-tools = "ask"` devuelve la
  pregunta, igual que `project-reads`.
- **La lista se mide, no se supone.** Empieza con `ToolSearch`, la única que el
  registro del 19 de diciembre nombra. Las demás candidatas entran cuando la
  primera tarea las mida con el CLI real.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `permission-rules`: la herramienta interna como quinta vía de resolución, con su
  procedencia, sus límites y su interruptor.
- `own-adapters`: la lista cerrada por adaptador y la marca en la petición.
- `gui-shell`, `mobile-companion`, `tui-shell`, `cli-contract`: la procedencia en
  palabras, lo que dice cada modo y la pregunta en «Pregunta todo».

## Impact

- `core/meltemi-adapters/src/claude/{mapping,permission}.rs`,
  `core/meltemid/src/{permissions,governance,config,pending}.rs`, `proto/`,
  `tui/`, `desktop/ui/` (escritorio y Android), `docs/`.
- Sin dependencias nuevas y sin red.
- La constitución no cambia. §3 pide aprobación para lo irreversible con efecto
  externo, y una herramienta interna no tiene efecto externo. §5 se respeta: el
  daemon no aprende el nombre de ninguna herramienta de ningún proveedor.
- El contrato crece de forma aditiva. Un daemon anterior ignora la marca y
  pregunta. Un adaptador anterior no la envía y se le pregunta.
- Seis entregas. Hasta la quinta, nada deja de preguntar.

## Fuera de alcance

- **Una regla para una herramienta MCP concreta.** Es lo que de verdad reduce el
  ruido de MCP, y pide que la regla distinga una herramienta de otra dentro de
  `other`. Queda anotada como propuesta futura, `regla-por-herramienta`.
- **Los agentes que hablan ACP sin adaptador de Meltemi.** Declaran ellos mismos
  la clase de sus herramientas, y eso no basta para conceder. Una lista por agente
  en el catálogo de flota es otra propuesta.
- **Los subagentes.** Lanzar uno sigue preguntando. Su gobierno es de
  `delegacion-gobernada`.
- **Reconocer comandos «de solo lectura».** Sigue descartado por la razón que dio
  `permisos-sin-ruido`: un intérprete que se equivoca concede.
- **Un modo sin preguntas.** Es `modo-sin-preguntas`.
