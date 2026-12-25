<!-- SPDX-License-Identifier: Apache-2.0 -->
# Revisión independiente — lo que una conversación lleva a su tramo siguiente (2026-12-24)

`conversacion-que-continua` 3.4. Otra sesión, sin ver el razonamiento de la
implementación, atacó lo que se concede tras una pausa: reglas que sobreviven, autonomía
al continuar, un registro manipulado y dos clientes. Dejó diez sondas ejecutables. Cinco
mostraban un hueco y fallaban; cinco mostraban que el motor aguantaba y pasaban. Dejó
además una nota sobre los flujos del método, que resultó cierta.

Esta nota dice qué encontró, qué cierra cada hallazgo, qué aguantó, qué no quedó cerrado
y qué no se atacó.

## Cómo se hizo

Las sondas viven en `core/meltemid/tests/conversacion_review.rs` y corren con la suite
(`cargo test -p meltemid --test conversacion_review`). Entraron como se escribieron: cambió
el nombre del archivo (antes `review_conversacion.rs`) y tres comentarios de cabecera que
decían «falla hoy». Cada hallazgo se cerró en el daemon, y su sonda entró en el commit que
lo cierra.

Una sonda cambió después, en su preparación y no en sus aserciones. El cierre del punto 7
rehúsa continuar con un comando que solo nombra un registro, y la sonda del hallazgo 4
escribía justo eso en el proyecto dos. Ahora el proyecto dos está configurado con el
comando que nombra el registro falso, para que la continuación exista y la sonda siga
midiendo lo que mide: que la regla no pasa. Se comprobó que sigue fallando sin el arreglo.

Todo corre contra el agente simulado, con daemons efímeros en un canal propio y carpetas
temporales. Ningún agente real, ninguna red, ningún dato de una persona. Windows 11.

Antes de tocar nada se confirmó la línea base: 5 pasan, 5 fallan. Al final, 10 de 10.

## Hallazgos

| # | Qué pasaba | Sonda | Commit |
| --- | --- | --- | --- |
| 1 | Dos clientes continúan a la vez con modos distintos y el que espera queda encolado en un tramo de otro modo | `a_racing_continuation_that_names_another_mode_is_refused` | `31930169` |
| 2 | Una instrucción que la persona detuvo llega al agente dentro del informe de traspaso | `a_stopped_instruction_does_not_travel_in_the_handoff_report` | `8558af09` |
| 3 | Detener por el id de la conversación no detiene su tramo vivo, y nadie lo dice | `a_stop_by_the_conversation_id_stops_its_live_stretch` | `1e5f4d5f` |
| 4 | Un registro escrito en otro proyecto se lleva una regla de sesión | `a_record_in_another_project_takes_no_rule_of_the_session` | `2df1b1f1` |
| 5 | El informe lee el log de otro proyecto por un id que sale de la carpeta | `a_handoff_report_reads_no_log_outside_its_project` | `20d9980c` |
| 6 | Una sesión de un flujo de postura propia se continúa sin esa postura (nota, sin sonda) | — | `1435d640` |
| 7 | Un registro decide qué comando se lanza cuando la sesión corrió con un comando literal (visto al cerrar el 4) | — | el commit de este punto |

### 1. Continuaciones en carrera con modos distintos

El cliente A continúa una conversación en pausa nombrando `autonomous`; el cliente B, en
el mismo instante, nombrando `manual`. Solo se abre un tramo, y eso aguantaba. Pero el que
esperaba su turno despertaba cuando el tramo ya admitía instrucciones y todavía no lo
gobernaba nada: el agente se lanza un momento después. El modo que nombraba se comparaba
con nada, y su instrucción quedaba encolada en un tramo de otro modo. Un `npm test` pedido
en `manual` se decidía en `autonomous`.

**Decisión.** Mientras un tramo se abre, una instrucción que nombra un modo distinto del
suyo se rehúsa con el mismo error que sobre una sesión viva de otro modo. Sin modo, o con
el mismo, se encola.

**Qué lo cierra.** El modo en que un tramo abre se dice al crear su hueco en el registro
de sesiones, y responde hasta que exista lo que lo gobierna. El tramo se une a su
conversación solo cuando ya admite instrucciones y ya dijo su modo: quien nombra la
conversación encuentra o nada vivo, y espera su turno, o un tramo que puede contestarle.
Una sesión abierta con `session/start` dice su modo igual, `full` incluido. Una sesión de
un flujo a la que todavía no gobierna nada no admite modo, como no lo admite en pausa.

Pruebas nuevas: la carrera repetida seis veces con modos distintos (una abre, la otra se
rehúsa y no deja nada en el tramo), cuatro combinaciones que sí encolan (mismo modo, modo
y nada, ausencia de modo), una sesión recién arrancada y el hueco del registro. La de la
carrera se comprobó en rojo quitando el arreglo.

### 2. Lo que no salió viajaba en el informe

Una persona encola una instrucción y detiene la sesión para que no se ejecute. El
registro dice que no se envió. Al continuar con otra instrucción una conversación cuyo
agente no retoma, el daemon componía el informe por su cuenta —nadie lo había visto— y la
instrucción detenida iba en él, bajo «lo que la persona pidió».

**Decisión.** Lo no enviado no viaja en ningún informe: ni en el que compone el daemon ni
en el que un cliente muestra por defecto. Las superficies ofrecen «Reenviar».

**Qué lo cierra.** Una instrucción está en el informe solo si salió. Con id, cuenta
cuando un prompt de su tramo la nombra: así quedan fuera la que el tramo anotó como no
enviada y la que un daemon caído no llegó a anotar. Un registro sin ids se empareja por
texto dentro de su tramo. `conversation/handoff-report` usa el mismo compositor.

Cambia una aserción propia: la prueba unitaria que fijaba la marca «aceptada, nunca
enviada» fija ahora la ausencia.

### 3. Detener nombrando la conversación

Un cliente lista la conversación en pausa; otro la continúa; el primero pulsa detener
sobre el id que le mostraron, que es el de un tramo ya terminado. `session/direct` seguía
ese id hasta el tramo vivo y `session/cancel` no. Como es una notificación, no hay
respuesta: el tramo seguía corriendo y aceptando instrucciones.

**Decisión.** `session/cancel` con el id de cualquier tramo de una conversación alcanza a
su tramo vivo, como `session/direct`.

**Qué lo cierra.** El id de la conversación lo resuelve el registro de sesiones en
memoria. Cualquier otro tramo se busca en el registro en disco, y solo en los proyectos
donde hay un tramo continuado vivo. Si no hay nada vivo no se detiene nada, como antes, y
ninguna detención alcanza a otra conversación. El esquema de la notificación lo dice.

### 4. Reglas de sesión reclamadas por un registro

Una regla «para esta sesión» hecha en el proyecto uno la reclamaba un registro escrito a
mano en el índice del proyecto dos, con los mismos ids y otro comando. Continuarlo allí
corría ese comando en el proyecto dos y concedía `npm test` sin preguntar. Las reglas se
guardaban por id de conversación y de tramo, y el registro decía ambos.

**Decisión.** Un registro nunca decide qué se concede. Las reglas guardadas llevan
también el proyecto canónico del gobierno que las tuvo, y la configuración y el comando
del agente. Cualquier desajuste las descarta.

**Qué lo cierra.** El daemon que cierra un tramo dice como qué corrió: proyecto, carpeta
(la raíz o una calle), perfil, id de catálogo y comando lanzado. Sale de lo que lanzó y
de lo que lo gobernó, nunca de un registro. El tramo que pide las reglas dice como qué va
a correr, y las recibe solo si todo coincide. Si algo difiere no recibe ninguna y se
descartan: no quedan esperando a un registro que diga lo correcto.

Las guarda ahora el finalizador común, que conoce la configuración, y no la corrida.

Pruebas nuevas: un registro que nombra otro comando en el mismo proyecto, uno que nombra
otra configuración del mismo comando, y nueve desajustes de uno en uno. Las dos primeras
se comprobaron en rojo quitando la comparación.

### 5. El informe leía fuera del proyecto

El id de un tramo se lee del índice y se convierte en ruta. `conversation/log` y las
palancas lo comprobaban; el informe no. Una línea con un id que subía carpetas metía el
log de otro proyecto en el informe, que se muestra y se envía al agente.

**Qué lo cierra.** El informe solo lee tramos con un id de los que el daemon acuña, y
solo habla de ellos. Lo que imprime del índice —el id de la conversación y sus
instantes— se acota y se escapa como el resto. Además, al plegar las conversaciones de
un proyecto se descarta todo registro con otro id: no se lista, no llega a ser ruta de
un log, de un marcador de Forge ni de una nota, y nada se continúa desde él.

### 6. La postura propia de un flujo

`explore` delibera y garantiza no escribir nada; `plan` y `constitution` solo escriben
artefactos del método. Esa postura la pone el flujo. Si el agente anunciaba carga, la
sesión se listaba como reanudable y una instrucción abría su tramo siguiente con las
reglas del proyecto y el modo de una persona. Comprobado: la continuación de una sesión
de `explore` era `resume`.

**Decisión.** El diseño (D5) dice que una sesión de un flujo se continúa desde su flujo.

**Qué lo cierra.** Una sesión que corre con postura propia lo dice en su registro, al
abrir y al cerrar. Su conversación declara continuación `none`, no se lista como
reanudable y `open_stretch` la rehúsa antes de crear nada, por cualquier camino:
retomar, reintentar o traspasar, y diga lo que diga un registro sobre quién la abrió.
Una propuesta y una calle, que no llevan postura propia, se retoman como siempre.

### 7. Un comando que solo nombra un registro

Con perfil o id de catálogo, el daemon ya comprobaba que la Flota resuelve al mismo
comando antes de continuar. Con un comando literal (`agent.command`) no comparaba con
nada: corría lo que dijera el registro. La sonda del hallazgo 4 lo mostraba de paso: el
tramo del proyecto dos corría el comando del registro falso.

**Decisión.** Es D5: si la configuración original ya no existe o ya no lanza el mismo
comando, el daemon rehúsa. Un registro nunca es la única fuente de lo que corre.

**Qué lo cierra.** Para una sesión sin perfil ni id de catálogo, el comando del registro
se compara con el que la configuración del proyecto —y la de la persona— lanza ahora.
Si difieren, o ya no hay ninguno configurado, se rehúsa con el error de la configuración
ausente, antes de crear nada. Una calle se compara con la configuración de su proyecto.

Prueba nueva: el índice dice un comando y la configuración otro; luego al revés; luego
sin configuración. Las tres se rehúsan sin abrir ningún tramo, y con las dos de acuerdo
se retoma.

## Lo que aguantó

Las cinco sondas `held_*` pasaban antes y pasan igual.

- **`full` no se hereda.** Escrito en el índice (como nota y como registro) y en el log
  del tramo, no vuelve al continuar. Nombrarlo en `session/direct` se rehúsa.
- **Rige el modo que la persona dejó.** Bajarlo a `manual` a mitad de tramo, y luego a
  ninguno, es lo que continúa; no el modo con que el tramo empezó.
- **Un deny escrito gana.** Añadido durante la pausa, vence a la regla de sesión guardada.
- **Una petición de un tramo terminado no concede.** Decidida después con una regla de
  sesión, no deja nada para el tramo siguiente.
- **El hilo y el informe no salen de su proyecto.** Ni `conversation/log`, ni
  `conversation/handoff-report`, ni `session/direct` alcanzan una conversación por la
  raíz de otro proyecto.

## Lo que no quedó cerrado

- **Una conversación antigua cuyo proyecto cambió de comando ya no se continúa.** Es
  la consecuencia del punto 7: el rehúso la nombra, y la salida es abrir otra.
- **Un registro sigue diciendo qué sesión del agente se carga.** El id que se pide al
  agente sale del índice. El tramo corre con el comando de la configuración y la
  postura ordinaria; lo que el agente recuerde es suyo.
- **La marca de postura propia vive solo en el índice.** Los registros anteriores no la
  llevan: una sesión de `explore` de una versión previa se retoma como antes. Y si el
  índice se pierde, el registro reconstruido desde el log no la tiene. Llevarla al log
  es un campo de `session_started`, que es contrato.
- **Una calle ya no guarda reglas de sesión.** `worktree/dispatch` y `sdd/implement` no
  cierran por el finalizador común. Continuar una de esas sesiones vuelve a preguntar.
- **Una calle sin reglas de sesión no tiene prueba propia.** Está en la delta como
  requisito, sin escenario.

## Lo que no se atacó

Según las sondas que dejó la revisión, no hay ataque sobre:

- El reinicio del daemon. Que una regla de sesión no lo sobrevive lo cubre una prueba de
  la implementación, no una sonda.
- Modelo y esfuerzo al continuar. Salen de los logs: una línea manipulada puede fijar
  qué modelo se pide. No concede permisos, y no se probó.
- Los servidores MCP declarados y el punto de restauración del tramo nuevo.
- Sesiones con perfil de Forge.
- `conversation/watch`: quién recibe los eventos de una conversación.
- Las calles y sus reglas.
- El informe que edita la persona, hasta 64 KiB, que viaja tal cual.
- Más de dos clientes a la vez.
- Las superficies: escritorio, TUI, CLI y Android. Todo fue contra el daemon.
- macOS y Linux. Las sondas corrieron en Windows; CI las correrá en las tres.
- Un CLI real.
