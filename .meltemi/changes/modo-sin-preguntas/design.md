# Design — modo-sin-preguntas

Maqueta: `docs/ux/mockups/meltemi-completo.html`, pantalla «Sin preguntas».
Texto de la enmienda: `enmienda.md`, en esta carpeta.

## Decisiones del mantenedor

**Aprobado el 21 de diciembre de 2026 por Guillmar Ortiz**, con la firma de la
enmienda (P1) y las seis recomendaciones tal como están (P2 a P7).

| | Pregunta | Decisión |
|---|---|---|
| P1 | ¿Firmas la enmienda de la constitución §3 con el texto de `enmienda.md`? | **Sí**. Conserva el registro, el punto de restauración y la denegación escrita, que son la diferencia del producto |
| P2 | ¿Qué sigue sin pasar aunque el modo esté activo? | **Tres cosas**: lo denegado por escrito, los archivos de reglas y configuración de Meltemi, y las preguntas del agente (D2) |
| P3 | ¿El modo dura un turno o toda la sesión? | **Las dos**, y la advertencia propone «este turno» (D4) |
| P4 | ¿Se puede activar desde el teléfono? | **Sí**, con dos pasos. Quien aprueba permisos uno a uno ya tiene ese poder (D9) |
| P5 | ¿Sigue concediendo con la aplicación cerrada? | **Sí**. Es como ya se comportan «Edita solo» y «Autónomo» (D6) |
| P6 | Al retomar una conversación, ¿vuelve sin preguntas? | **No**. Vuelve al modo que tenía antes (D5) |
| P7 | ¿Se puede arrancar una sesión ya sin preguntas? | **Sí**, con la misma advertencia. Nunca desde un archivo (D3) |

## D1 — El modo concede a través del proxy

«Sin preguntas» no es un atajo que evita a Meltemi: es una respuesta que Meltemi da.
Cada llamada sigue llegando al punto único de decisión, `Governance::decide`
(`core/meltemid/src/governance.rs:175`), y sale concedida con la procedencia
`mode:full`. Queda escrita en el registro igual que una concedida por «Autónomo».

El orden de `decide` no cambia; el modo nuevo entra en su quinto paso:

1. Un `deny` escrito deniega.
2. Los archivos de reglas y de configuración de Meltemi preguntan.
3. «Pregunta todo» pregunta.
4. Una regla `allow` concede, con la procedencia de la regla.
5. El modo concede por lista. **`full` concede todo lo que llega aquí.**
6. Leer el proyecto pasa.
7. Pregunta.

La regla va antes que el modo para que el registro diga lo más preciso: si la
persona ya había permitido `npm test`, lo concedió su regla y no el modo.

El agente no se entera. El contrato ya lo dice del cambio de autonomía: es la
postura de Meltemi y a ningún agente se le comunica
(`proto/schemas/v1/session-autonomy.schema.json`).

**Alternativa descartada**: lanzar el CLI con sus permisos apagados
(`--dangerously-skip-permissions` y equivalentes). El agente dejaría de preguntar, y
Meltemi dejaría de ver. El registro quedaría hueco justo en la sesión que más lo
necesita, y la denegación escrita no se aplicaría.

## D2 — Lo que no pasa

**Lo denegado por escrito.** Es el paso 1 y ya funciona así en todos los modos. La
advertencia dice cuántas reglas `deny` alcanzan a la sesión, para que la persona
sepa qué red tiene debajo. Un `deny` de comando casa por prefijo, al principio de
la línea y al principio de cada comando encadenado en ella. Lo que el texto no
muestra —un alias, una variable, `sh -c`— lo sigue esquivando: es un cinturón, no
una garantía, y la documentación lo dirá.

**Los archivos que dicen qué se concede.** `permissions.toml` y `config.toml` de
Meltemi, en el proyecto y en la carpeta de configuración del usuario. Son los
archivos «sellados» que el motor ya distingue (`core/meltemid/src/tree.rs`, campo
`sealed`). Si el modo los concediera, la primera llamada de un agente podría borrar
el `deny`, y el punto anterior dejaría de ser cierto. Cuando exista el almacén de
reglas aceptadas de `reglas-de-un-repositorio-ajeno`, entra en la misma lista: un
agente que lo escribiera se aceptaría a sí mismo las reglas de un repositorio.

**Las preguntas del agente.** Cuando el agente pregunta algo a la persona, la
petición no es un permiso: la cola ya la distingue (`pending.rs:261`,
`offers.rs:95`). Contestarla por la persona sería inventar su respuesta.

**Los flujos con postura fija.** Explorar y la autoría del método rehúsan hoy
cualquier modo (`server.rs:3539`). Siguen rehusando.

**Lo que nadie puede saber.** Los pasos 1 y 2 se escribieron para modos en los
que «no se puede saber» termina en una pregunta. Aquí terminaría en una concesión,
así que el modo no contesta donde el motor no puede saber: una ruta que no se
puede ubicar ni leyéndola como la leería una herramienta, y una escritura de
archivos que no dice de cuáles. Las dos preguntan. Lo encontró la revisión
independiente, y es la raíz de casi todo lo que encontró.

**Los registros del daemon.** La enmienda dice que la renuncia «queda en el
registro». Un registro que el agente puede reescribir con una edición concedida no
responde de nada, así que la carpeta de datos del daemon —los registros de las
sesiones y su índice— entra en la lista de lo sellado, igual que la carpeta de la
configuración del usuario entera y no solo sus dos archivos.

Todo lo demás pasa: comandos, red, herramientas MCP, rutas fuera del proyecto y
las rutas que gobiernan al agente (`.git/hooks/`, `.claude/settings.json`).

**Por qué pasan las rutas que gobiernan.** El ejemplo del propio mantenedor, crear
tres agentes en `.claude/agents/`, toca una. Si siguieran preguntando, el modo no
sería lo que se pidió. Y protegerlas no cerraría la persistencia: con el modo
activo el agente ya puede escribir fuera del proyecto. La defensa aquí no es la
pregunta sino la cuenta (D8): al terminar, la conversación nombra cada archivo que
cambia lo que el agente puede hacer.

**Alternativa descartada**: una lista de comandos peligrosos que pregunten siempre.
Meltemi no interpreta el shell (`permisos-sin-ruido` D2). Una lista así promete una
protección que `cd x && …` deshace.

## D3 — Se activa con un acto explícito

El modo se pide con `session/set-autonomy` y `mode: "full"`. La petición lleva dos
campos nuevos: `until` (`turn` o `session`) y `acknowledged: true`. Sin cualquiera
de los dos, el daemon rehúsa antes de tocar nada. Con otro modo, `until` se rehúsa:
ninguno más termina solo, y un campo que se ignoraría es una promesa que no se
cumple. El daemon no puede saber que una persona leyó la advertencia; el
campo existe para que ningún cliente llegue al modo por descuido, y para que el
registro diga qué cliente lo afirmó.

Lo que no puede activarlo:

- **Ningún archivo.** No hay clave de configuración, de proyecto ni de usuario, que
  lo fije. Una configuración de la flota, un perfil de Forge y una receta tampoco.
- **Ningún ofrecimiento.** El daemon ofrece un modo tras tres concesiones
  (`permisos-sin-ruido` D7). Nunca ofrece este.
- **Ninguna herencia.** Una sesión que nace de otra (reanudación, bifurcación,
  traspaso, chat lateral, trabajador delegado) no lo recibe.

Arrancar una sesión ya sin preguntas se permite, con la misma advertencia y los
mismos campos. La persona que escribe «haz esto y no me preguntes» no debería tener
que esperar a la primera pregunta para decirlo. La sesión queda registrada como
arrancada sin modo y entrando en él acto seguido: así el registro de su arranque
no guarda nada que una continuación pueda heredar, y la entrada dice hasta cuándo
y quién lo declaró igual que cualquier otra.

`worktree/dispatch` lo rehúsa siempre: una calle no arranca sin preguntas, lo pida
quien lo pida.

En la CLI, `--yes` hace de acto explícito cuando no hay terminal. Un guion que lo
pasa lo escribió alguien; lo que no se admite es que el modo llegue sin que nadie
lo haya escrito en esa orden.

## D4 — Dura un turno o la sesión

`until: "turn"` devuelve la sesión al modo anterior cuando termina el turno en
curso, por cualquier causa: fin normal, interrupción o fallo. Si no hay turno en
curso, vale para el siguiente. Los mensajes en cola son turnos posteriores y ya no
lo tienen.

`until: "session"` dura hasta que la persona salga del modo o el proceso de la
sesión termine o se pause.

**Parar es dejar de conceder.** Cuando la persona interrumpe el turno o cancela la
sesión, el modo termina en esa petición, no cuando el agente acaba de cerrar. Lo
que el agente todavía pida de salida ya no lo concede el modo. Es la lectura
estricta de «interrumpir también lo termina», y la única que no deja una ventana
abierta entre el gesto de parar y el final real del turno.

Un modo pedido para toda la sesión no se gasta por interrumpir un turno: deja de
conceder mientras ese turno se cierra y vuelve en el siguiente, que es el de la
instrucción que la persona acaba de dar. Una sesión que ya terminó no entra en el
modo: nadie quedaría para cerrarlo.

Pedir el modo otra vez con otro alcance cambia el alcance y nada más: el tramo
sigue siendo el mismo, con su recuento y su modo de vuelta, y el registro anota la
nueva declaración.

La advertencia propone «este turno». La intención habitual es «haz esta tarea sin
interrumpirme», y un modo que se apaga solo al acabarla no deja una sesión abierta
de par en par durante horas.

**Alternativa descartada**: un plazo en minutos. Un turno puede durar más que
cualquier plazo razonable, y cortarlo a la mitad deja una tarea a medias con
preguntas que nadie mira.

## D5 — No sobrevive a nada

El modo es del tramo en que se activó. Al retomar una conversación, la sesión nueva
arranca en el modo que regía antes de «Sin preguntas», y la conversación lo dice en
una línea. El daemon lo deja escrito en el registro de la sesión nueva, como un
cambio de autonomía de causa `resumed`, para que las cuatro superficies lo lean del
mismo sitio.

El motor lo garantiza en su base, no en cada llamada: ninguna postura con la que se
construye una sesión admite el modo, venga de un registro, de un archivo o de la
sesión que continúa. El índice de sesiones guarda el modo al que se vuelve y nunca
este; si una línea escrita a mano lo dijera, se lee como ninguno. Es la única excepción a «continuar conserva la autonomía»
(`permisos-sin-ruido` D7). Quien retoma puede pedirlo otra vez, con la misma
advertencia y la misma declaración: `conversacion-que-continua` deja elegir el modo
al enviar, y este no es una excepción a esa regla, sino a la herencia.

Un reinicio del daemon tampoco lo conserva.

## D6 — No depende de quién esté mirando

`decide` no consulta si hay un cliente conectado: lo que un modo concede se concede
igual. La denegación sin clientes actúa sobre lo que se escala a una persona, y eso
no cambia: una pregunta del agente o un archivo de reglas, sin nadie conectado, se
deniega al vencer la gracia.

La advertencia lo dice: el modo sigue concediendo aunque se cierre la ventana.

## D7 — Se ve siempre y se sale con un gesto

- **Compositor.** La ficha de autonomía pasa a `--danger`, con su icono y la palabra
  «Sin preguntas», y dice el alcance: «este turno» o «toda la sesión». El marco del
  compositor lleva un filo del mismo tono, quieto.
- **Conversación.** Cada llamada concedida dice «concedido · sin preguntas».
- **Barra lateral y pestaña.** La fila de la conversación lleva el icono del modo con
  su nombre accesible.
- **Barra de estado.** «1 sesión sin preguntas», con acceso a ella.
- **Salir.** La lista de autonomía se abre con «Volver a <modo anterior>» arriba. Un
  gesto, sin confirmación: bajar nunca la pide.

Nada de esto se anima. El color no es el único portador: siempre hay palabra.

**Se ve desde todas las superficies, la active quien la active.** Los eventos de
una sesión solo llegan a quien la abrió o la observa, y la lista de sesiones se
lee de vez en cuando: sin más, el escritorio no se enteraría de que el teléfono
puso una sesión sin preguntas. Por eso el modo viaja en la notificación de estado
(`session/state`), que llega a toda conexión, y un cambio de modo se afirma como
una transición. La notificación sigue sin llevar nada del proyecto.

## D8 — Rinde cuentas

Al salir del modo, por la causa que sea, el daemon escribe en el registro el cambio
de autonomía con un recuento de lo que el modo concedió: comandos, salidas a la red,
rutas fuera del proyecto, archivos que gobiernan al agente, borrados y movimientos,
y lo demás. Lo compone el daemon, así que las cuatro superficies dicen lo mismo.

Cada petición se cuenta una vez, en la primera clase de esta lista en la que cabe:
lo que gobierna, comandos, red, fuera del árbol, borrados y movimientos, lo demás.
Así las clases suman el total. Se cuenta en el momento de escribir la decisión y
con el registro tomado, de modo que el recuento es exactamente lo que el registro
nombra como concedido por el modo antes de la salida.

La causa de la salida es una de cuatro: la persona, el final del turno, el final de
la sesión o la continuación de una conversación que terminó en el modo.

La conversación lo muestra en una línea con acceso al registro filtrado por ese
tramo. Los archivos que gobiernan se nombran uno a uno.

## D9 — Desde el teléfono, con dos pasos

Un dispositivo autorizado ya decide cada permiso de una sesión. Activar el modo le
da ese mismo poder de una vez, no uno nuevo. El compañero lo ofrece al final de la
lista, con la advertencia completa y una segunda pulsación sobre un botón que
nombra el modo. Bajar es inmediato, como hoy.

**Alternativa descartada**: permitirlo solo desde el equipo. El teléfono es el
puesto desde el que el mantenedor quiere dejar trabajo corriendo; negárselo ahí
lleva a activarlo «para toda la sesión» antes de salir, que es peor.

## Pantallas

**Lista de autonomía** (escritorio, TUI y teléfono). Quinta entrada, separada de las
demás por una línea: «Sin preguntas…» con la descripción «Concede todo salvo lo que
denegaste por escrito. Pide confirmación».

**Advertencia.**

- Título: «Trabajar sin preguntas».
- Texto: «El agente ejecutará comandos, usará la red y cambiará archivos dentro y
  fuera de este proyecto sin pedirte permiso.»
- «Lo que sigue igual»:
  - «Lo que denegaste por escrito sigue denegado (2 reglas).» o «No tienes reglas de
    denegación.»
  - «Cada llamada queda en el registro de la sesión.»
  - «Punto de restauración de las 10:42: deshace lo que cambie dentro del proyecto,
    no lo que salga de él.» o «Esta carpeta no tiene punto de restauración. Lo que
    el agente borre no se podrá deshacer desde Meltemi.»
  - «Si el agente te pregunta algo, te seguirá esperando.»
  - «Sigue concediendo aunque cierres la ventana.»
- «Hasta cuándo»: «Hasta que termine este turno» (elegido) · «Toda la sesión».
- Botones: «Cancelar», con el foco, y «Activar sin preguntas», en `--danger`. Enter no
  activa. Lo pulsado en el primer medio segundo no cuenta.

**Ficha del compositor**: «Sin preguntas · este turno».

**Línea de cierre**: «Sin preguntas terminó con el turno. Concedió 14 llamadas: 9
comandos, 2 fuera del proyecto y 3 archivos que cambian lo que el agente puede
hacer. Ver en el registro».

**Al retomar**: «Esta conversación corría sin preguntas. Ahora está en "Edita
solo".»

**Lo que la implementación precisó en las pantallas.**

- La advertencia lleva una línea más en «Lo que sigue igual»: «Las reglas y la
  configuración de Meltemi siguen pidiéndote permiso.» Es la tercera de las cosas
  que no pasan (P2) y quien active el modo va a encontrársela.
- La línea del punto de restauración dice «Esta sesión no tiene punto de
  restauración», no «esta carpeta»: una conversación continuada no toma uno
  aunque la carpeta lo tenga de antes.
- Enter cierra la advertencia siempre, también con el foco en «Activar sin
  preguntas». Activar pide un clic, o la barra espaciadora sobre ese botón.
- El lanzador ofrece el modo igual que el compositor de una sesión viva (P7). Su
  advertencia no puede contar las reglas de denegación ni decir la hora del punto
  de restauración, porque la sesión aún no existe: dice que el punto se toma al
  arrancar si la carpeta es un repositorio con historia. La declaración vale para
  ese arranque y se gasta con él.
- El acceso al registro del tramo es «Ver el tramo», que lleva a la línea donde
  empezó: desde ahí cada llamada concedida lo dice. El registro filtrado en un
  panel propio llega con `paneles-a-un-gesto`.
- Una sesión «variante» creada a partir de otra no copia el modo.

**TUI**: la entrada en la lista de autonomía abre una confirmación cuya opción por
defecto es cancelar.

**CLI**: `meltemi autonomy <sesión> full --until turn|session`. Con terminal,
imprime la advertencia y pregunta: solo una `y` es un sí, y Enter conserva el modo
(código `13`). Sin terminal, exige `--yes`; sin él rehúsa con el código `17`, que es
nuevo, y no pide nada al daemon. La pregunta va por la salida de errores, como las
demás del aprobador, para que la salida estándar quede para `--json`.

En el shell interactivo la advertencia se abre sobre «Cancelar» y Enter la cierra.
Activar pide ir a «Activar sin preguntas» con Tab y pulsar `y`: el mapa de teclas
del shell no tiene barra espaciadora. La hora del punto de restauración se dice en
UTC, porque el binario no lleva datos de zonas horarias.

## Lo que encontró la revisión independiente

La tarea 1.8 pedía que otra sesión atacara el motor sin ver este razonamiento,
con una prueba que fallara por cada hallazgo. Aguantaron el acto explícito, el
final del modo en todos sus caminos, las preguntas del agente y el ofrecimiento.
No aguantaron dos promesas, lo sellado y lo denegado, por una misma razón: el modo
convertía en concesión cada caso en que el motor no podía saber.

Once hallazgos, todos con prueba, todos cerrados:

1. Los archivos sellados se escribían con una grafía que el árbol no ubica:
   relativa, desde `~`, por el espacio de dispositivos (`\\.\C:\…`), por el recurso
   administrativo del propio equipo, o como flujo (`::$DATA`).
2. Un `deny` de ruta se levantaba con esas mismas grafías.
3. Un archivo sellado nombrado en un argumento que el motor no lee pasaba.
4. La carpeta de la configuración del usuario, y la que la contiene, se entregaban.
5. Una herramienta de archivos que trae un verbo llamado `command` se leía como un
   comando, y la carpeta que nombraba, como el sitio donde corre.
6. El archivo de reglas del usuario se podía crear con otras mayúsculas cuando su
   carpeta aún no existía.
7. Interrumpir el turno no paraba un modo pedido para toda la sesión.
8. El recuento podía perder una concesión que el registro atribuía al modo.
9. Un archivo que gobierna, escrito con una grafía rara, se contaba como «fuera
   del árbol» y no se nombraba.
10. Un `deny` de la clase `execute` no alcanzaba un comando enviado con otra clase.
11. Un registro de sesión que dijera `full` hacía que la lista de sesiones lo
    mostrara para una sesión ya terminada. Solo se mostraba; no regía.

Y dos mitigaciones de la familia que el diseño daba por aceptada, porque este
modo es el que convierte el fallo en concesión: el registro de la propia sesión
ya no se puede reescribir con una edición, y un `deny` de comando alcanza también
al que va segundo en la línea.

Al cerrarlos salió uno más, del mismo origen: el `deny` de una carpeta sobre una
clase de archivos no alcanzaba a una herramienta sin clasificar que nombrara un
archivo de ella. También está cerrado y probado.

## Lo que no se verificó

- Que un turno en curso siga cuando se desconecta el último cliente. D6 solo afirma
  que el modo no depende de ello.
- Cómo se compone con la caja de arena propia de Codex: un comando concedido puede
  chocar con ella y volver como una petición de escalada, que el modo concedería. No
  se midió.
- El límite del turno en un agente que encadena turnos por dentro.
- Que la advertencia se entienda. Se prueba con el mantenedor sobre la maqueta.
- Las ramas de macOS y Linux de las grafías de ruta. Todo se ejecutó en Windows.
- Lo que una herramienta sin clasificar hace con un archivo que no nombra. Como
  con un comando, Meltemi no puede saberlo: la defensa sigue siendo el recuento.
- Un cambio de modo entre dos tareas de `sdd/implement`. La revisión lo señaló sin
  probarlo; una sesión terminada ya no entra en el modo, que es lo que lo cerraría.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| El agente hace algo que no se puede deshacer | La advertencia lo dice con el punto de restauración a la vista; el alcance por defecto es un turno; el recuento al terminar |
| El modo queda encendido sin que nadie lo recuerde | Señal en compositor, barra lateral y barra de estado; no sobrevive a retomar |
| Un cliente lo activa sin persona | `acknowledged` obligatorio, nunca desde archivo, y el registro nombra al cliente |
| Un agente se quita la denegación | Los archivos de reglas siguen sellados en todos los modos |
| Deja algo que se ejecuta después | El recuento nombra cada archivo que gobierna; la documentación lo explica |
| El motor concede de más por un defecto | Revisión independiente antes de que una superficie lo ofrezca, como en `permisos-sin-ruido` |

## Entregas

0. La firma (P1) y la enmienda aplicada. 1. Motor, contrato y registro, con la
revisión independiente. 2. Escritorio y Android. 3. TUI y CLI. 4. Documentación y
prueba con una sesión real.
