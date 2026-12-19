<!-- SPDX-License-Identifier: Apache-2.0 -->
# Smoke conducido — permisos-sin-ruido (2026-12-19)

Windows 11, Claude Code 2.1.336 con la sesión ya iniciada de su CLI, modelo `haiku`.
Daemon de depuración con extremo, datos y configuración propios, sobre un repositorio
de prueba. Un guion decide por el mismo contrato que usan las superficies: pide la
cola, contesta y acepta la regla de sesión cuando el daemon la ofrece.

Las mismas tres instrucciones, dos veces, con el **mismo daemon**. Solo cambia el
adaptador: el de v0.2.58, que es el que estaba instalado, y el de esta tanda.

## La medida

| Lo que hace el agente | Peticiones, adaptador v0.2.58 | Decisiones | Peticiones, esta tanda | Decisiones |
| --- | --- | --- | --- | --- |
| Crea tres archivos en `.claude/agents/` | 6 | 1 | 3 | **1** |
| Hace una pregunta con opciones | 2 | 2 | 1 | **1** |
| Busca `*.md` sin decir dónde | 1 | 1 | 1 | **0** |
| Lee `README.md` | 1 | 0 | 1 | 0 |
| Ejecuta `node --version` dos veces | 2 | 1 | 2 | 1 |
| Usa `ToolSearch` | 1 | 1 | 1 | 1 |
| **Total** | **13** | **6** | **9** | **4** |

- Con v0.2.58 completo, sin reglas de sesión ni lecturas contenidas, las trece
  peticiones habrían llegado a la persona. Esa columna no se midió: es la lectura de
  lo que hacía el daemon anterior.
- **La pregunta doble, confirmada con el CLI real.** Cada escritura protegida llegaba
  dos veces con el mismo `toolCallId`. Ahora, una.
- **La respuesta perdida, confirmada y corregida.** Con el adaptador anterior, la
  persona elige «Papaya» dos veces y el CLI anota que no contestó. Con el nuevo, elige
  una vez, el CLI anota la respuesta y el agente contesta `CHOSEN Papaya`. Esto cierra
  lo que `2026-08-16-preguntas-del-agente-cli-real.md` dejó pendiente.
- La escritura llega como `diff`, y la cola trae sus líneas.
- El registro tiene las dos reglas creadas y qué regla decidió cada llamada.

## Las superficies

El escritorio y el compañero reales, sobre un daemon simulado, mirados en capturas:
la pregunta en el compositor, «Siempre…», el menú de autonomía con sus reglas, el
ofrecimiento, la bandeja, el tema claro y las dos vistas del teléfono.
`npm run test:decisions-ui` recorre lo mismo.

Encontrado y corregido al mirar:

- La bandeja y el teléfono decían `claude-code` donde la conversación dice Claude Code.
- El cambio se dibujaba con una línea vacía de más.
- La confirmación del teléfono tenía los rótulos a la izquierda.

## Encontrado y no corregido aquí

- `ToolSearch` pide permiso. Es una herramienta interna del CLI: carga la descripción
  de otras y no toca nada. Como no nombra ni comando ni ruta, no admite regla y
  pregunta cada vez. Queda nombrada `herramientas-internas-del-agente` en el plan.
- Un adaptador del `PATH` gana al que viaja junto al daemon. Es la precedencia
  declarada, y en una instalación los dos son el mismo archivo; en una prueba de
  desarrollo hay que poner el propio delante, o se mide el instalado.

## Sin comprobar

- Un teléfono físico, macOS y Linux con el CLI real.
- Codex con sesión real: sus reglas pasan por el mismo motor y sus pruebas, contra el
  protocolo simulado.
- Una rutina de trabajo larga. Esta medida son tres instrucciones cortas.
