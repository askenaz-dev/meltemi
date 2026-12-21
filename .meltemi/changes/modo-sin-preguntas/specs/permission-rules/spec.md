# permission-rules — delta

## MODIFIED Requirements

### Requirement: Modos de autonomía como posturas por sesión

Una sesión SHALL poder declarar un modo de autonomía, y el daemon SHALL
componerlo con las reglas del usuario en el punto único de evaluación, en este
orden y sin excepción:

1. Un `deny` del usuario SHALL prevalecer sobre cualquier modo.
2. **Manual** SHALL convertir en pregunta todo lo demás, incluido lo que las
   reglas concederían.
3. Una regla `allow` del usuario SHALL conceder en los modos **semi**,
   **autónomo** y **sin preguntas** lo mismo que concede sin modo: la persona
   aprobó de forma explícita lo que la regla nombra.
4. Sin regla que la conceda, toda operación fuera del árbol, de efecto
   irreversible o de clase desconocida SHALL escalar a una persona en los modos
   manual, semi y autónomo (constitución §3).
5. Lo demás SHALL resolverlo el modo, por lista: **semi** SHALL conceder la
   lectura, la búsqueda y la edición contenidas en el árbol de la sesión;
   **autónomo** SHALL conceder además borrar y mover contenidos en el árbol
   cuando la sesión tiene punto de restauración.
6. **Sin preguntas** (`full`) SHALL conceder toda petición que llegue a este
   punto, incluidas las del punto 4: la persona renunció a esa aprobación para
   esta sesión con un acto explícito (constitución §3, enmendada).

WHERE la contención no pueda afirmarse —ruta ausente, sin resolver o fuera del
árbol— la petición SHALL escalar en manual, semi y autónomo.

Sin modo declarado SHALL regir el usuario con sus reglas y la lectura contenida,
sin composición alguna.

En todos los modos, incluido sin preguntas, un archivo de reglas o de
configuración de Meltemi SHALL preguntar, y una pregunta del agente a la persona
SHALL esperar su respuesta.

NO SHALL existir modo alguno que omita el proxy de permisos, conceda opciones
que el agente no ofreció, o altere la denegación constitucional sin clientes de
lo que se escala a una persona.

#### Scenario: El deny del usuario sobrevive a cualquier modo

- **WHERE** una regla del usuario deniega una petición
- **WHEN** la sesión corre en modo autónomo o sin preguntas
- **THEN** la petición SHALL denegarse igualmente

#### Scenario: Lo irreversible escala aunque el modo sea autónomo

- **WHEN** una petición sin regla ejecuta un comando o sale a la red en modo autónomo
- **THEN** SHALL escalar a una persona

#### Scenario: Una regla del usuario concede también en semi y en autónomo

- **WHERE** una regla del usuario permite un comando
- **WHEN** el agente lo pide en modo semi o autónomo
- **THEN** SHALL concederse sin preguntar, con procedencia de regla

#### Scenario: Fuera del árbol pregunta también en autónomo

- **WHEN** una edición fuera del árbol, o con una ruta que sale de él por `..` o por un enlace, llega en modo autónomo
- **THEN** SHALL escalar a una persona

#### Scenario: Una herramienta desconocida pregunta también en autónomo

- **WHEN** llega en modo autónomo una herramienta sin clase conocida y sin regla
- **THEN** SHALL escalar a una persona

#### Scenario: Manual retira lo que las reglas concederían

- **WHERE** una regla del usuario concede una petición
- **WHEN** la sesión corre en modo manual
- **THEN** la petición SHALL escalar a una persona

#### Scenario: Semi concede solo lo contenido

- **WHEN** una edición dentro del árbol de la sesión llega en modo semi
- **THEN** SHALL concederse
- **AND** una edición cuya contención no pueda afirmarse SHALL escalar

#### Scenario: Autónomo borra solo lo que se puede restaurar

- **WHEN** llega en modo autónomo el borrado de un archivo del árbol
- **THEN** SHALL concederse si la sesión tiene punto de restauración
- **AND** SHALL escalar si no lo tiene

#### Scenario: Sin modo, la resolución es la de siempre

- **WHEN** una sesión no declara modo
- **THEN** la resolución SHALL ser la de las reglas del usuario y la lectura contenida, sin composición

#### Scenario: Ningún modo omite el proxy

- **WHEN** se recorren los modos admitidos
- **THEN** ninguno SHALL omitir el proxy de permisos
- **AND** ninguno SHALL alterar la denegación sin clientes de lo que se escala

#### Scenario: Sin preguntas concede un comando sin regla

- **WHEN** llega en modo sin preguntas un comando que ninguna regla nombra
- **THEN** SHALL concederse sin preguntar
- **AND** el registro SHALL decir que lo concedió el modo sin preguntas

#### Scenario: Sin preguntas concede fuera del árbol y lo que gobierna al agente

- **WHEN** llega en modo sin preguntas una edición fuera del árbol o de un archivo que gobierna al agente
- **THEN** SHALL concederse sin preguntar

#### Scenario: Sin preguntas no abre los archivos de reglas de Meltemi

- **WHEN** llega en modo sin preguntas la escritura del archivo de reglas o de configuración de Meltemi
- **THEN** SHALL escalar a una persona

#### Scenario: Una pregunta del agente espera también sin preguntas

- **WHEN** el agente pregunta algo a la persona en modo sin preguntas
- **THEN** la petición SHALL esperar su respuesta
- **AND** el modo NO SHALL contestarla

#### Scenario: La regla decide antes que el modo sin preguntas

- **WHERE** una regla del usuario permite un comando
- **WHEN** el agente lo pide en modo sin preguntas
- **THEN** el registro SHALL nombrar la regla como procedencia y no el modo

### Requirement: La autonomía se cambia con la sesión abierta

El daemon SHALL aceptar el cambio de autonomía de una sesión viva, incluida la
ausencia de modo. El cambio SHALL regir desde la petición siguiente, y las
peticiones en espera que el nuevo modo concede SHALL resolverse con esa
procedencia. El modo SHALL ser de la sesión y NO SHALL recordarse para otra;
continuar una conversación terminada SHALL conservar el que tenía, salvo el modo
sin preguntas: una conversación que lo tenía SHALL continuar en el modo que
regía antes de activarlo. El daemon NO SHALL subir la autonomía por su cuenta.

#### Scenario: Continuar una conversación conserva su autonomía
- **WHERE** una sesión terminó en modo manual
- **WHEN** la persona la continúa
- **THEN** la sesión reanudada SHALL estar en modo manual

#### Scenario: Subir la autonomía resuelve lo que esperaba
- **WHILE** espera una edición contenida en el árbol
- **WHEN** la persona pasa la sesión a semi
- **THEN** la edición SHALL concederse con la procedencia del modo

#### Scenario: Bajar la autonomía rige desde la siguiente
- **WHEN** la persona pasa la sesión a manual
- **THEN** la siguiente petición SHALL escalar aunque una regla la conceda

#### Scenario: El cambio queda en el registro
- **WHEN** la autonomía cambia
- **THEN** el registro SHALL contener el modo anterior y el nuevo

#### Scenario: Continuar no devuelve el modo sin preguntas
- **WHERE** una sesión pasó de semi a sin preguntas y terminó
- **WHEN** la persona la continúa
- **THEN** la sesión reanudada SHALL estar en modo semi

### Requirement: Se ofrece el modo que habría evitado las preguntas

WHEN una persona ha concedido en una sesión tres peticiones que un modo habría
concedido, la petición siguiente de esa clase SHALL llevar ese modo como
ofrecimiento. La superficie SHALL mostrarlo sin desplazar las opciones, y la
persona SHALL poder descartarlo para el resto de la sesión. El modo sin
preguntas NO SHALL ofrecerse nunca.

#### Scenario: La cuarta edición ofrece dejar de preguntar
- **WHEN** la persona concedió tres ediciones contenidas y llega la cuarta
- **THEN** la petición SHALL ofrecer el modo semi

#### Scenario: No se ofrece lo que no ayudaría
- **WHEN** la persona concedió tres comandos
- **THEN** la petición NO SHALL ofrecer un modo

#### Scenario: Sin preguntas no se ofrece aunque ayudaría
- **WHEN** la persona concedió diez comandos distintos en una sesión
- **THEN** ninguna petición SHALL ofrecer el modo sin preguntas

## ADDED Requirements

### Requirement: Sin preguntas se activa con un acto explícito

El daemon SHALL poner una sesión en modo sin preguntas solo ante una petición
que lo nombre, diga hasta cuándo y declare que la persona vio la advertencia.
Una petición sin esa declaración o sin su alcance SHALL rehusarse sin cambiar el
modo, y una que dé alcance a otro modo SHALL rehusarse también. El modo NO
SHALL leerse de ningún archivo de configuración, de proyecto, de configuración
de la flota, de perfil ni de receta, y una sesión que nace de otra NO SHALL
heredarlo. Un flujo con postura fija SHALL rehusarlo como rehúsa los demás
modos.

#### Scenario: Sin la declaración no se activa

- **WHEN** un cliente pide el modo sin preguntas sin declarar que la persona vio la advertencia
- **THEN** el daemon SHALL rehusar
- **AND** la sesión SHALL conservar su modo

#### Scenario: Ningún archivo lo activa

- **WHERE** un archivo de configuración del usuario o del proyecto nombra el modo sin preguntas
- **WHEN** una sesión arranca
- **THEN** la sesión NO SHALL estar en modo sin preguntas

#### Scenario: Una sesión nacida de otra no lo hereda

- **WHERE** una sesión corre sin preguntas
- **WHEN** nace de ella un trabajador delegado o una conversación lateral
- **THEN** la sesión nueva NO SHALL estar en modo sin preguntas

#### Scenario: Arrancar sin preguntas exige la misma declaración

- **WHEN** se pide arrancar una sesión en modo sin preguntas con la declaración
- **THEN** la sesión SHALL arrancar en ese modo
- **AND** su registro SHALL nombrar al cliente que lo declaró

#### Scenario: Una calle no arranca sin preguntas

- **WHEN** se pide despachar una calle en modo sin preguntas
- **THEN** el daemon SHALL rehusar

### Requirement: Sin preguntas termina solo y rinde cuentas

El modo sin preguntas SHALL durar lo que la petición dijo: hasta el final del
turno o mientras viva la sesión. Al terminar el turno por cualquier causa, una
sesión activada para un turno SHALL volver al modo que tenía. WHEN la persona
interrumpe el turno o cancela la sesión, el modo SHALL dejar de conceder desde
esa petición, sin esperar a que el agente termine. Al salir del modo,
el registro SHALL contener cuántas peticiones concedió y de qué clase: comandos,
salidas a la red, rutas fuera del árbol, archivos que gobiernan al agente,
borrados y movimientos, y las demás. Los archivos que gobiernan al agente SHALL
quedar nombrados.

#### Scenario: El turno termina y el modo con él

- **WHERE** una sesión en semi pasó a sin preguntas hasta el final del turno
- **WHEN** el turno termina
- **THEN** la sesión SHALL volver a semi
- **AND** el mensaje siguiente de la cola SHALL correr en semi

#### Scenario: Interrumpir también lo termina

- **WHERE** una sesión corre sin preguntas hasta el final del turno
- **WHEN** la persona interrumpe el turno
- **THEN** la sesión SHALL volver al modo que tenía
- **AND** lo que el agente pida mientras cierra ese turno NO SHALL concederlo el modo

#### Scenario: El recuento nombra lo que gobierna

- **WHERE** el modo sin preguntas concedió dos comandos y la escritura de `.claude/settings.json`
- **WHEN** la sesión sale del modo
- **THEN** el registro SHALL decir dos comandos y un archivo que gobierna al agente
- **AND** SHALL nombrar ese archivo
