# Design — pulido-de-la-sesion

## Context

El puente del cliente pregunta `status` cada dos segundos y emite
`ConnState::Connected` con cada respuesta (`core/meltemi-client/src/bridge.rs`).
El almacén `conn` guarda cada emisión como un objeto nuevo, así que todo lo que lo
lee se vuelve a ejecutar: la semilla de `App.svelte`, que vacía la cola y la
repide; el ámbito del grupo de trabajo en `SessionDetail` y en `Home`; y el estado
del coordinador en `LeadPanel`.

## Decisions

### D1 — Se corrige en el almacén, no en cada lector

`startConnListener` compara lo que llega con lo que hay. Dos estados conectados con
la misma versión y el mismo extremo son el mismo enlace, y no se publican otra vez.
Corregirlo en la semilla dejaría a los otros cuatro lectores con el mismo defecto y
al próximo con la misma trampa.

La regla vive en un módulo puro (`link.ts`) con su prueba. Un fallo se publica
siempre: el compañero móvil cuenta los intentos por las veces que llega.

`uptimeSeconds` y `sessions` viajan en el estado y ninguna vista los lee. Pasan a
ser «los del momento de conectar», y así queda escrito junto al tipo.

### D2 — Lo que dependía sin querer de la repetición

La semilla repetida hacía de sondeo para datos que el daemon no notifica. Al
quitarla, cada uno recibe lo que necesita:

| Dato | Cómo se mantiene al día |
|---|---|
| Permisos | `permission/changed`, que ya trae la cola entera |
| Estado de las sesiones | `session/state` |
| Si una sesión terminada se puede reanudar | La afirmación de estado no lo trae: al terminar una sesión se consulta la lista una vez |
| Proyectos y changes | No hay notificación. Una consulta tranquila cada 10 s, que sustituye en su lugar y nunca vacía |
| Identidad de la malla | Solo al conectar y desde Ajustes: cada lectura ejecuta un comando del usuario |

Los 10 s salen de que una compuerta esperando es uno de los momentos en que se
llama a una persona, y hoy ese aviso llega por esta consulta.

### D3 — El permiso no es un aviso

Un aviso dice algo que pasó. Un permiso es algo que espera, y ya tiene tres sitios
donde esperar. La atención del sistema operativo se conserva intacta: es la que
llama a quien no está mirando. El vencimiento conserva su aviso, porque ahí sí se
perdió algo; dice el título de la sesión y no su identificador.

### D4 — Un fragmento vacío es conocido, no desconocido

`classifyUpdate` devolvía lo mismo para «no lo entiendo» y «no dice nada». Se
separan. El fragmento vacío se anota en el turno abierto, o en un turno nuevo sin
partes si todavía no hay ninguno, de modo que la propiedad «todo evento sale
exactamente una vez» se conserva. Un tipo desconocido mantiene su línea y su
nombre: ocultarlo sería perder un hecho.

### D5 — Qué rótulos se traducen

Solo los genéricos: los que Meltemi escribe en sus adaptadores y sus equivalentes
exactos, cuando además coinciden con la clase que ACP declara para la opción. La
pregunta de un agente («Rewrite it», «Patch it») llega con los rótulos del agente y
se muestra intacta. Traducir por la clase sola perdería lo que el agente preguntó.

### D6 — Enter con un turno en curso encola

| Tecla | Sesión esperando | Turno en curso |
|---|---|---|
| Enter | envía | encola |
| Mayús+Enter | salto de línea | salto de línea |
| Ctrl/Cmd+Enter | envía | interrumpe y envía |
| Ctrl/Cmd+Mayús+Enter | envía | encola |

Enter se pulsa por costumbre, e interrumpir cuesta el trabajo del turno. Los dos
acordes conservan su significado para quien ya los usa. Cada control sigue
mostrando su tecla, y con un turno en curso ninguno se llama «Enviar».

La composición IME se respeta con `isComposing` y con el código 229, que es lo que
algunos motores web envían en la tecla que confirma la composición.

### D7 — El ancho se guarda como la altura

El mismo patrón que ya existe para la división interna (`nav-split.ts`): aritmética
pura con prueba, un `separator` enfocable con valor y límites, y escritura al
soltar y nunca durante el arrastre. Entre 200 y 480 px, y nunca más del 45 % de la
ventana. Doble clic o Supr vuelven al ancho por defecto.

### D8 — El daemon avisa cuando un vencido sale de la cola

Una petición vencida sigue visible diez segundos y después desaparece de la cola. Esa
salida solo la causa el reloj, y el daemon no la notificaba: el sondeo accidental de
D1 la tapaba. Sin él, «1 esperando» se quedaría hasta que ocurriera otra cosa. El
daemon programa el aviso al vencer. La spec viva ya pedía notificar los cambios de la
cola.

### D9 — El teléfono, con la misma vara

El compañero comparte el almacén de conexión y tenía el mismo defecto, más visible:
cada dos segundos vaciaba la lista de sesiones, reabría el registro de la sesión y
retiraba los botones del permiso. D1 lo corrige. Lo que muestra depende de
`session/state`, `session/event` y `permission/changed`, que llegan a toda conexión, y
las calles ya se leían a petición.

Además, lo suyo: un turno con solo pensamientos dibujaba una tarjeta vacía; los
finales y los errores se leían en crudo; la marca de persistente seguía la clase de
ACP, que es la misma para «durante esta sesión» y para «siempre», y comparaba el
rechazo con un identificador que no existe; y nada decía que un permiso esperaba si se
estaba en otro destino. Son los cuatro verbos de siempre: ninguno se añade.

## Risks / Trade-offs

- Si el daemon dejara de enviar una notificación, la interfaz ya no lo taparía cada
  dos segundos. Es lo que pide el requisito vivo, y las vistas de Sesiones y
  Permisos conservan su consulta de cinco segundos mientras están abiertas.
- Quien tenía la costumbre de separar líneas con Enter enviará antes de tiempo
  alguna vez. Un turno se puede interrumpir, y el texto del compositor lo avisa.
