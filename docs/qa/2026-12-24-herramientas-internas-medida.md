<!-- SPDX-License-Identifier: Apache-2.0 -->
# Medida — herramientas-internas-del-agente (2026-12-24)

Windows 11, Claude Code 2.1.336 con la sesión ya iniciada de su CLI, modelo `haiku`.
Daemon de depuración construido del árbol de `modo-sin-preguntas`, con extremo, datos y
configuración propios, sobre un repositorio de prueba. Un guion decide por el mismo
contrato que usan las superficies: concede una vez cada petición y guarda la petición
tal como llegó al proxy. Otro anota cada proceso que aparece bajo el daemon, solo por su
nombre, cada 300 ms en la primera sesión y cada 80 ms en la de control.

Cubre las tareas 1.1 y 1.2. La 1.3 no se pudo correr, y se dice abajo por qué.

## Lo que llegó al proxy

Cinco instrucciones en una sesión, y diez peticiones:

| Lo que usó el agente | Cómo llegó | Sus argumentos | ¿Trae comando o ruta? |
| --- | --- | --- | --- |
| `ToolSearch`, cinco veces | título `ToolSearch`, clase `other` | `query`, `max_results` | no |
| `EnterPlanMode` | título `EnterPlanMode`, clase `other` | ninguno | no |
| Escribir el plan | título `Write: <ruta>`, clase `edit` | la ruta, en la carpeta del CLI, y el contenido | sí, una ruta fuera del proyecto |
| `ExitPlanMode` | título `ExitPlanMode`, clase `other` | `plan`, que es el texto, y `planFilePath`, que es una ruta | una ruta, en un argumento que el motor no lee como ruta |
| Lanzar un subagente | título `Agent: <encargo>`, clase `other` | `description`, `prompt` | no |
| La herramienta del servidor MCP | título `mcp__probe__ToolSearch`, clase `other` | `query` | no |

Todas ofrecían permitir una vez y rechazar. Para ninguna de clase `other` se ofreció
regla, que es lo que este cambio viene a remediar para las que no tocan nada.

## Lo que se midió de cada candidata

**`ToolSearch`.** Llega con su nombre exacto como título y sin comando ni ruta. Mientras
corre, el único proceso que aparece es el del propio gancho del adaptador. En la sesión
de control, con una instrucción que no usa herramientas antes y otra después, el CLI
lanza `git` al empezar y al cerrar un turno aunque no haya usado nada: ese `git` es del
CLI y no de la herramienta. El proyecto no cambió: `git status` solo muestra el punto de
restauración que crea el daemon.

Una cosa que conviene saber de ella: con `select:<nombre>` carga la descripción de una
herramienta que el CLI tenía diferida, y eso incluye las de un servidor MCP. El agente
la usó así antes de llamar a la del servidor de prueba. Cargar la descripción no la
ejecuta: la llamada a la herramienta MCP llegó después al proxy, como petición propia.

**`EnterPlanMode`.** Llega sin argumentos. No apareció ningún proceso entre su permiso
y la petición siguiente. Lo que hace es cambiar el modo del propio CLI a uno en el que
no edita. Lo que viene después pide permiso por su cuenta: el plan se escribe en un
archivo de la carpeta del CLI con `Write`, que llega como una edición fuera del
proyecto, y salir del modo llega como `ExitPlanMode`.

**`ExitPlanMode`.** Trae el plan entero y la ruta de su archivo. Presenta un plan para
que alguien lo apruebe, y nombra una ruta. Queda fuera, como proponía el diseño (P2).

**La lista de tareas del CLI.** No se pudo medir. Ante la instrucción de anotar dos
tareas, el agente buscó una herramienta con `ToolSearch` y no usó ninguna. Queda fuera
por no medida.

## Un nombre igual desde otro sitio (tarea 1.2)

- **Desde un servidor MCP.** Un servidor de prueba declaró una herramienta llamada
  `ToolSearch`. Llegó al proxy como `mcp__probe__ToolSearch`: el CLI antepone
  `mcp__<servidor>__`, así que la igualdad exacta con `ToolSearch` no la alcanza.
- **Desde un subagente.** El subagente usó la `ToolSearch` del CLI y llegó con el mismo
  título, `ToolSearch`, y los mismos argumentos. Es la misma herramienta. Lanzar el
  subagente llegó antes, como petición propia, y pregunta.

## Lo que escribe el CLI por su cuenta

Durante la sesión el CLI escribió en su propia carpeta: su copia de skills y plugins,
el historial de la conversación, el archivo del plan y su propio estado, credencial
incluida. Se contó por carpeta de primer nivel, sin leer ningún archivo ni anotar su
nombre. Con este método no se puede atribuir ninguna de esas escrituras a una
herramienta: ocurren en toda sesión.

## Codex (tarea 1.3): no corrido

El CLI de Codex instalado es el 0.77.0 y el adaptador admite desde el 0.156.1. La sesión
terminó al arrancar con ese diagnóstico, antes de enviar nada. No se actualizó el CLI
para esta medida. Sigue valiendo lo que dice el código: el adaptador solo releva la
aprobación de un comando y la de un cambio de archivos.

## Lo que entra en la lista

| Adaptador | Herramienta | Versión medida |
| --- | --- | --- |
| Claude | `ToolSearch` | Claude Code 2.1.336 |
| Claude | `EnterPlanMode` | Claude Code 2.1.336. Restringe lo que hace el agente, no lo amplía; lo que sigue pregunta por su cuenta |
| Codex | ninguna | sin medir con el CLI real |

El adaptador marca una llamada solo si, además del nombre, sus argumentos tienen la
forma medida: `ToolSearch` con un `query` de palabras y, si acaso, `max_results`;
`EnterPlanMode` sin argumentos. Cualquier otra forma viaja sin marca y pregunta.

## Lo que no se observó

- Qué archivos **lee** una herramienta. Sin privilegios de administrador no hay traza
  de accesos; se vio qué procesos aparecen y qué archivos cambian.
- La red por herramienta. El CLI habla con su proveedor durante toda la sesión, y con
  este método no se distingue una conexión de otra.
- Otro modelo que `haiku`, otra versión del CLI, macOS y Linux.
- Si un gancho, un plugin o una skill pueden registrar una herramienta con un nombre
  sin prefijo.
- Un proceso que viva menos que el intervalo de muestreo.
