<!-- SPDX-License-Identifier: Apache-2.0 -->
# Smoke conducido — herramientas-internas-del-agente (2026-12-24)

Windows 11, Claude Code 2.1.336 con la sesión ya iniciada de su CLI, modelo `haiku`.
Daemon, cliente y adaptador de depuración construidos del árbol final de este cambio,
juntos en una misma carpeta, con extremo, datos y configuración propios, sobre un
repositorio de prueba. Un guion decide por el mismo contrato que usan las superficies.
Cubre la tarea 6.3.

## Las tres instrucciones del 19 de diciembre

Las mismas de `2026-12-19-permisos-sin-ruido-smoke.md`, en una sesión sin modo
(«Según tus reglas»), aceptando la regla de sesión cuando el daemon la ofrece.

| Lo que hace el agente | Peticiones | Decisiones de la persona el 19 | Hoy |
| --- | --- | --- | --- |
| Crea tres archivos en `.claude/agents/` | 3 | 1 | 1 |
| Hace una pregunta con opciones | 1 | 1 | 1 |
| Busca `*.md` y lee `README.md` | 2 | 0 | 0 |
| Ejecuta `node --version` dos veces | 2 | 1 | 1 |
| Usa `ToolSearch` | 1 | 1 | **0** |
| **Total** | **9** | **4** | **3** |

El registro dice por qué pasó cada una: dos por la regla de sesión de la escritura, una
por la del comando, dos por la lectura del proyecto y `ToolSearch` con la procedencia
`internal`.

## Manual, y lo demás de la lista

Otra sesión, con cuatro instrucciones:

| Instrucción | Modo | Lo que llegó al proxy | Pasó sin preguntar | Procedencia |
| --- | --- | --- | --- | --- |
| `ToolSearch` con `select:NotebookEdit` | sin modo | `ToolSearch`, `other`, marcada interna | sí | `internal` |
| La misma | Pregunta todo | la misma | **no**: llegó a la persona | la persona |
| `EnterPlanMode` | sin modo | antes, `ToolSearch` con `select:EnterPlanMode`; después, `EnterPlanMode` sin argumentos, las dos marcadas | sí, las dos | `internal` |

- En «Pregunta todo», la entrada de la cola dijo `internal: true` y que no se ofrece
  regla porque el modo es manual. `permission/rules` dijo `internalTools: ask_manual`.
- Sin modo, `permission/rules` dijo `internalTools: pass`.
- La marca la puso el adaptador: llega en `_meta.meltemi.internal` de la llamada, con la
  clase `other` intacta.
- Nada cambió en el repositorio de prueba salvo los tres archivos que el agente creó por
  instrucción y el punto de restauración del daemon.

## Lo que no se probó

- El interruptor `internal-tools = "ask"` con el CLI real: lo cubren las pruebas.
- Codex con el CLI real: el instalado es el 0.77.0 y el adaptador admite desde el
  0.156.1.
- macOS y Linux, otro modelo y otra versión del CLI.
- Las superficies con este daemon: se miraron en el navegador sobre un daemon simulado.
