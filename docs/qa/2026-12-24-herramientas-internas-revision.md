<!-- SPDX-License-Identifier: Apache-2.0 -->
# Revisión independiente — herramientas-internas-del-agente (2026-12-24)

Otra sesión, sin leer el diseño, atacó el motor después de las entregas 2 y 3 y antes
de que ningún adaptador marcara nada. Trabajó con peticiones hechas a mano y pasadas por
los tipos del propio protocolo, que es como el daemon las recibe, y con el cargador de
configuración, el de reglas, la cola y la resolución de la flota tal como el daemon los
llama. Dejó 33 sondas: 24 fallaban, una por agujero, y 9 mostraban al motor aguantando.
Todas quedan en la suite, en `core/meltemid/tests/internal_tools_review.rs`.

Cubre la tarea 4.1. La lista del adaptador, que es la entrega 5, se escribió después y
con lo que aquí se decidió.

## Lo que se atacó

- Una petición marcada que hace algo: un comando o una ruta bajo un nombre de argumento
  que el motor no tenía, una lista de nombres, una dirección escrita como dos nombres, un
  verbo, lo que la llamada muestra y su título.
- La marca: dónde va, de qué tipo es, escrita dos veces.
- Quién puede enviarla: un catálogo que llega con el repositorio, un programa con el
  nombre del adaptador en el `PATH`, un id que solo se parece.
- La precedencia: un `deny` escrito, una clase que falta o que el protocolo no lee, lo
  que el protocolo descarta antes de que el daemon lo vea, el modo sin preguntas.
- El interruptor: otras grafías, otro tipo, otro nombre.
- El contrato, las superficies y el registro: una regla escrita con el nombre de una
  procedencia, un título que dibuja la marca, la respuesta «permitir siempre», un valor
  que el cliente no conoce.
- Una calle que se continúa.

## Lo que encontró

Ninguno estaba publicado: hasta la entrega 5 ningún adaptador marca.

| | Lo que pasaba | Lo que lo cierra |
| --- | --- | --- |
| Una calle continuada | Al continuar una calle la configuración se leía de la carpeta de la calle, donde el archivo del proyecto puede no estar. Se perdía `internal-tools = "ask"`, y también `project-reads = "ask"`, que ya se perdía antes de este cambio | La configuración de una calle continuada es la de su proyecto, como ya lo eran sus reglas |
| Una llamada sin clase | Una llamada marcada sin `kind` pasaba, y un `deny` de `other` no la alcanzaba porque la regla se compara con el título | El paso concede solo con clase `other` tal como llegó. Sin clase, pregunta |
| Un `deny` por nombre | Quien escribía `deny` con el nombre de la herramienta no la detenía | Un `deny` cuyo `tool` es el título exacto de la llamada hace que pregunte. No se inventa una denegación por título |
| Un catálogo del repositorio | `[fleet] registry` en la configuración del proyecto declaraba `bundled` a un programa del propio repositorio, y el daemon le creía | Propio es solo el id que declara `bundled` el catálogo compilado en el daemon |
| Un programa en el `PATH` | Un programa llamado como el adaptador, encontrado antes en el `PATH`, se tomaba por el que viaja con Meltemi | Además, lo que se ejecuta tiene que ser el archivo de la carpeta del daemon, con sus argumentos |
| Un comando con otro nombre | `commands`, `command_line`, `shell`, `exec`, `run`, `argv`, `program` y otros pasaban con una línea de comando hecha de palabras | Una lista más ancha de nombres que anuncian un comando, una ruta o una dirección, en singular y plural. Y los argumentos tienen que ser planos |
| Una ruta con otro nombre | `file`, `output`, `dir`, `folder`, `cwd` y otros pasaban con un nombre de archivo que aún no existe o que está una carpeta más abajo | La misma lista |
| Una lista de nombres | `LICENSE Makefile`, `+LICENSE` o `HEAD:LICENSE` pasaban: solo se buscaba el texto entero en el árbol | Cada palabra se busca por separado, tras cortar por espacio, coma, más y dos puntos |
| Un programa sin su extensión | `build` pasaba con `build.cmd` en la raíz | La palabra se compara con cada entrada de la raíz, con y sin extensión y sin mirar mayúsculas |
| Un dispositivo | `NUL`, `CON` o `COM1` pasaban | Un nombre reservado de dispositivo no es una palabra |
| Lo que la llamada muestra y su título | Con argumentos vacíos, un comando en el título o en el texto mostrado no se leía | El título pasa la misma lectura que los argumentos, y la llamada no puede mostrar nada ni traer resultado |
| Una actualización desnuda | Una petición que solo traía el id de una llamada anunciada antes pasaba sin que nadie la leyera | La llamada tiene que describirse: título y argumentos |
| Lo que el protocolo descarta | Un lugar o un contenido que el protocolo no sabe leer llegaba como lista vacía, y pasaba | `locations` y `content` tienen que faltar. Una lista vacía pregunta |
| Una regla con nombre de procedencia | Una regla escrita con `tool = "internal"` concedía un comando y quedaba en el registro igual que una herramienta interna. Lo mismo valía ya para `mode:` y `read:` | Esa regla no se carga y deja un diagnóstico. Las superficies leen la procedencia por su forma entera |
| Un título que dibuja la marca | En la bandeja de la TUI la marca iba tras el título, que escribe el agente | La marca va antes de la clase y del título, y los dos se dibujan con el símbolo de la marca escapado |
| Una razón en el teléfono | La razón de un fallo, que escribe el agente, iba en la misma línea y con el mismo separador que la procedencia | La procedencia es un elemento propio con un icono, y la razón se dice como razón |
| Otra grafía del interruptor | `"Ask"`, `"never"` o `"deny"` dejaban la concesión puesta | Solo `"allow"` la deja. Lo demás pregunta, y lo que no es `"ask"` deja un diagnóstico |
| Otro nombre del interruptor | `internal_tools`, `internal-tool` o `[permission]` se ignoraban en silencio | `internal_tools` es un alias. Una grafía que claramente es este ajuste se lee como él y se dice |
| Un interruptor que no es texto | `internal-tools = false` descartaba el archivo entero, con el otro `ask` del usuario | El interruptor se lee aparte, como valor de cualquier tipo |
| «Permitir siempre» | Si el agente solo ofrecía «permitir siempre», la concesión contestaba eso | El paso contesta con «permitir una vez» o pregunta |
| Una razón que el cliente no conoce | Un valor nuevo de `internalTools` hacía ilegible toda la respuesta de `permission/rules` | El cliente lo lee como desconocido y no muestra nada |

Tres sondas no encontraron un agujero del motor sino algo que se decidió de otra forma,
y se cambiaron diciéndolo en la propia sonda:

- **Palabras con forma de esquema y verbos.** `shell:startup` o `{"action":"delete"}` no
  se distinguen de `select:Read` sin enseñarle al daemon la sintaxis de una herramienta, y
  el daemon no aprende ninguna. Se detienen donde la herramienta se conoce: el adaptador
  marca una llamada solo si sus argumentos tienen la forma medida.
- **El modo sin preguntas.** Mientras dura, una herramienta interna se anota como
  `mode:full` y entra en la cuenta del tramo. Es lo que se quiere: el modo concede todo lo
  que le llega por su propia regla, y su cuenta es de todo lo que contestó.
- **Un flujo de postura fija.** `meltemi rules` no decía nada de las internas. Ahora dice
  lo que el flujo hace con ellas, y `deny` cuando lo que rige la sesión deniega toda
  herramienta sin clase.

## Lo que aguantó

- Solo el booleano `true` en `_meta.meltemi.internal` de la llamada es la marca, también
  después de pasar por los tipos del protocolo: no un texto, un número, otro sitio, ni una
  clave escrita dos veces.
- La precedencia por encima del paso: `deny` escrito, archivos sellados, manual, la regla
  de una persona y la de la sesión, el flujo que deniega todo.
- Las grafías de una ruta, una dirección, una variable o un trozo de línea de comando, y
  los parecidos Unicode de sus separadores.
- Un id que solo se parece al propio, una entrada `custom` que toma su id, un comando
  literal junto al id y un perfil con su nombre.
- Un proyecto no retira la pregunta que el usuario pidió.
- La entrada de la cola dice `internal` solo donde el daemon la habría concedido.
- Un daemon o un cliente de antes de los campos se siguen leyendo.
- El daemon no nombra ninguna herramienta de ningún proveedor.

## Encontrado y no corregido aquí

- **Una clase que el protocolo no conoce llega como `other`.** El tipo del protocolo
  tiene un valor por defecto para lo que no reconoce, así que una clase de un protocolo
  posterior, o escrita de otra forma, llega al daemon como `other` y no como ausente. El
  daemon no puede distinguirla. Lo que lo impide hoy es que la marca solo se honra de un
  adaptador propio, que escribe sus clases con esos mismos tipos. Cerrarlo pide que el
  daemon lea las peticiones de permiso antes de que lo haga el protocolo. Su sonda fija lo
  que llega, para que un cambio de la biblioteca se note.
- **Lo que el protocolo descarta entero.** Un campo que no puede leer (`locations` que no
  es una lista, un `_meta` que no es un objeto) llega como ausente. El daemon lee la
  llamada tal como la tiene, y lo que se cayó antes no lo ve.
- **Un error de tipo en cualquier otra clave descarta todo el archivo de configuración.**
  Es anterior a este cambio y vale para todos los ajustes. Queda como propuesta futura.
- **Cómo lee una regla una llamada sin clase.** Una regla sobre `other` no alcanza a una
  llamada que no declara clase, porque se compara con el título. Es anterior a este
  cambio. Aquí solo se cerró que la marca la hiciera pasar.

## Lo que no se atacó

- El adaptador con el CLI real: un argumento que no se esperaba, un nombre igual desde un
  servidor MCP. La medida (`2026-12-24-herramientas-internas-medida.md`) da la forma de
  cada petición, y la entrega 5 lo recorre con el proveedor simulado.
- Codex con su CLI real.
- macOS y Linux.
- Las superficies en un dispositivo: se miraron en el navegador y en pruebas.
