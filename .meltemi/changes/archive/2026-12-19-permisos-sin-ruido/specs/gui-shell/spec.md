# gui-shell — delta

## MODIFIED Requirements

### Requirement: La pregunta se contesta donde se escribe

Mientras una sesión espera una decisión, la zona del compositor SHALL presentar
la petición, lo que se va a hacer y sus opciones como un listado recorrible con
teclado, activable con Enter o con su número. Un rótulo genérico —permitir una
vez, permitir durante la sesión, permitir siempre, rechazar— SHALL decirse en el
idioma de la superficie; cualquier otro SHALL mostrarse tal como el agente lo
envió. SHALL decidir por el mismo verbo que la bandeja, y NO SHALL constituir una
segunda cola. El registro de la petición y de su decisión SHALL conservarse en la
conversación, junto a la herramienta que la pidió.

El orden SHALL ser fijo: permitir una vez, permitir en la sesión con su alcance,
permitir siempre, rechazar. Una opción con la que el agente deja de preguntar por
su cuenta SHALL quedar dentro de permitir siempre y SHALL decir que Meltemi no
verá lo que siga.

La aparición NO SHALL animar el layout: nada se mueve bajo el cursor mientras se
decide. NO SHALL tomar el foco de quien está escribiendo, y una tecla pulsada
antes de que la pregunta se pueda leer NO SHALL decidir. WHERE las opciones no
caben, el listado SHALL desplazarse dentro de sí mismo y NO SHALL desplazar el
panel.

La última opción SHALL ser una salida de texto libre, y su rótulo SHALL decir
qué hará realmente: interrumpir el turno y relevarlo con el texto. NO SHALL
presentarse como una respuesta a la pregunta mientras el protocolo de permisos
no transporte texto.

#### Scenario: La pregunta aparece en el compositor y se contesta con teclado

- **WHILE** una sesión espera una decisión
- **THEN** el compositor SHALL presentar sus opciones recorribles con teclado
- **AND** activar una SHALL decidir por el mismo verbo que la bandeja

#### Scenario: Un rótulo genérico se dice en el idioma de la superficie

- **WHEN** la petición ofrece «Allow once» como opción de permitir una vez
- **THEN** la conversación y la bandeja SHALL decirlo en el idioma de la superficie

#### Scenario: El rótulo propio del agente no se toca

- **WHEN** un agente pregunta con sus propias opciones
- **THEN** cada opción SHALL mostrarse tal como el agente la envió

#### Scenario: La pregunta aparece sin mover nada

- **WHEN** la petición llega
- **THEN** NO SHALL animarse el layout
- **AND** ningún control SHALL desplazarse bajo el cursor

#### Scenario: Muchas opciones se desplazan dentro del listado

- **WHERE** las opciones exceden el alto disponible
- **THEN** el listado SHALL desplazarse dentro de sí mismo
- **AND** el panel NO SHALL desplazarse

#### Scenario: La salida de texto libre dice lo que hará

- **WHEN** se ofrece la salida de texto libre
- **THEN** su rótulo SHALL decir que interrumpe el turno y lo releva con el texto
- **AND** NO SHALL presentarse como una respuesta a la pregunta

#### Scenario: Escribir no decide

- **WHILE** la persona escribe en el compositor
- **WHEN** llega una petición
- **THEN** el foco SHALL seguir en el texto
- **AND** la tecla siguiente NO SHALL decidirla

### Requirement: El permiso se lee con la herramienta que lo pidió

Una petición de permiso SHALL mostrarse junto a la herramienta que la provocó cuando
esta está a la vista. Mientras espera, la fila de la herramienta SHALL decir que
espera una decisión, y las opciones SHALL ofrecerse una sola vez en la conversación.
Una vez resuelta SHALL reducirse a una línea con su resultado y quién la decidió, con
la regla que la resolvió accesible en palabras. Una petición cuyo contenido difiere
del de la herramienta SHALL nombrarlo.

#### Scenario: Un permiso decidido por una regla ocupa una línea

- **WHEN** una regla resuelve el permiso de una herramienta
- **THEN** la conversación SHALL mostrar el resultado y que lo decidió una regla, en
  una línea junto a la herramienta
- **AND** el turno del agente NO SHALL partirse

#### Scenario: Un permiso pendiente ofrece sus opciones

- **WHILE** un permiso espera una decisión
- **THEN** la conversación SHALL mostrar la petición con sus opciones, una sola vez
- **AND** la fila de la herramienta SHALL decir que espera

## ADDED Requirements

### Requirement: Permitir siempre dice qué, dónde y hasta cuándo

Permitir siempre SHALL abrir, en el mismo espacio y por gesto de la persona, el
alcance y el lugar de la regla: el exacto o el más amplio cuando el daemon lo
propone, y esta sesión o este proyecto. SHALL nombrar el archivo que se escribe
antes de escribirlo, y SHALL permitir volver sin decidir. La conversación SHALL
decir después qué regla se creó.

#### Scenario: La regla del proyecto se confirma con su archivo
- **WHEN** la persona elige permitir siempre en el proyecto
- **THEN** la superficie SHALL mostrar qué permite y el archivo donde se guarda
- **AND** SHALL decidir solo cuando la persona confirma

#### Scenario: Volver no decide
- **WHEN** la persona abre permitir siempre y vuelve
- **THEN** la petición SHALL seguir esperando con sus opciones

### Requirement: La autonomía se ve y se cambia en el compositor

El compositor de una sesión viva SHALL mostrar siempre su autonomía, también cuando
no hay modo, con un nombre que diga lo que hace. Desde ahí la persona SHALL poder
cambiarla, ver las reglas que rigen la sesión y retirar las de sesión. Cada opción
SHALL decir qué deja pasar y qué sigue preguntando. WHEN la petición trae un modo
como ofrecimiento, la superficie SHALL mostrarlo en una línea con su acción y su
descarte.

#### Scenario: Se cambia sin salir de la conversación
- **WHEN** la persona elige otra autonomía en el compositor
- **THEN** la sesión SHALL seguir viva con ella
- **AND** el compositor SHALL mostrar la nueva

#### Scenario: Autónomo dice que los comandos siguen preguntando
- **WHEN** se abre la lista de autonomía
- **THEN** la opción autónoma SHALL decir que un comando sin regla pregunta

#### Scenario: Una regla de sesión se retira desde el compositor
- **WHEN** la persona retira una regla de sesión
- **THEN** la lista SHALL dejar de mostrarla
- **AND** la siguiente petición igual SHALL preguntar
