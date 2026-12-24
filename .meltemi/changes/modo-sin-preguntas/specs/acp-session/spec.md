# acp-session — delta

## ADDED Requirements

### Requirement: El tramo sin preguntas queda escrito de principio a fin

El registro de una sesión SHALL contener la entrada al modo sin preguntas con el
modo anterior, hasta cuándo se pidió y el cliente que declaró la advertencia, y
la salida con su causa —la persona, el final del turno o el final de la sesión—
y el recuento de lo concedido. Cada decisión tomada dentro del tramo SHALL
nombrar el modo, como ya hace con los demás. Lo compone el daemon, de modo que
toda superficie lea lo mismo.

Una sesión arrancada sin preguntas SHALL quedar registrada como arrancada sin
modo y entrando en él a continuación. WHEN una sesión continúa una conversación
que terminó sin preguntas, su registro SHALL decir que el modo ya no rige y en
cuál arranca.

#### Scenario: La entrada dice quién y hasta cuándo

- **WHEN** una sesión entra en modo sin preguntas hasta el final del turno
- **THEN** su registro SHALL contener el modo anterior, ese alcance y el cliente que lo declaró

#### Scenario: La salida dice por qué y cuánto

- **WHEN** el turno termina y la sesión sale del modo sin preguntas
- **THEN** su registro SHALL decir que salió por el final del turno
- **AND** SHALL contener el recuento de lo concedido por clase

#### Scenario: Una sesión que muere sin preguntas también cierra el tramo

- **WHERE** una sesión corre sin preguntas
- **WHEN** su proceso termina
- **THEN** el registro SHALL contener la salida del modo con su recuento

#### Scenario: El arranque sin preguntas no deja nada que heredar

- **WHEN** una sesión arranca sin preguntas
- **THEN** el registro de su arranque NO SHALL nombrar ese modo
- **AND** SHALL contener a continuación la entrada, con su alcance y el cliente que lo declaró

#### Scenario: La continuación lo deja escrito

- **WHERE** una sesión terminó sin preguntas
- **WHEN** la persona continúa la conversación
- **THEN** el registro de la sesión nueva SHALL decir que el modo ya no rige y en cuál arranca

## MODIFIED Requirements

### Requirement: El estado de cada sesión se notifica a todo cliente conectado

`meltemid` SHALL notificar a **toda** conexión iniciada cada transición de
estado de **cualquier** sesión, sin que el cliente la pida y sin importar qué
conexión abrió esa sesión. La notificación SHALL afirmar el estado completo
—identificador de sesión, raíz del proyecto, estado, el instante desde el que
la sesión está en ese estado, cuántos permisos suyos esperan decisión, y el modo
de autonomía que rige— y NO SHALL expresar una diferencia respecto de un estado
anterior ni llevar número de secuencia: aplicarla dos veces, o aplicar dos de
ellas en cualquier orden, SHALL converger al último estado afirmado.

Un cambio del modo de autonomía SHALL notificarse igual que una transición de
estado, a toda conexión iniciada: el modo es parte de cómo está una sesión, y
una sesión que otra superficie puso sin preguntas SHALL verse en todas.

Al iniciar, una conexión SHALL recibir el estado actual de cada sesión que el
daemon conoce **antes** de recibir cualquier transición posterior, de modo que
una conexión que llega tarde no dependa de haber visto la transición que la
precedió.

La notificación NO SHALL llevar contenido del proyecto, de la instrucción ni
del turno: lo que un cliente no podía leer antes SHALL seguir sin poder
leerlo.

WHERE una conexión no alcance a leer las notificaciones al ritmo en que se
emiten y alguna se pierda, el daemon SHALL volver a afirmar el estado de cada
sesión conocida a esa conexión, de modo que un hueco se repare sin que el
cliente tenga que advertirlo ni pedir nada. El daemon NO SHALL dejar el hueco
registrado solo de su lado.

#### Scenario: Una transición llega a un cliente que no inició la sesión

- **WHEN** un cliente abre una sesión y otro cliente distinto está conectado al mismo daemon
- **THEN** el segundo cliente recibe la notificación de cada transición de esa sesión sin haberla pedido
- **AND** el estado que recibe es el mismo que devolvería la lista de sesiones en ese instante

#### Scenario: Una conexión nueva recibe el estado actual antes de cualquier transición

- **WHEN** una conexión se inicia mientras ya hay sesiones en curso
- **THEN** recibe una afirmación del estado de cada sesión conocida antes de cualquier transición posterior
- **AND** una transición ocurrida durante ese envío llega después y corrige lo afirmado, sin perderse

#### Scenario: La notificación afirma el estado entero y es idempotente

- **WHEN** una conexión aplica dos veces la misma notificación, o aplica dos notificaciones de una sesión en orden invertido
- **THEN** el estado con el que queda es el de la última notificación afirmada
- **AND** ninguna de las dos lecturas exige un número de secuencia ni un estado previo

#### Scenario: Un rezago se repara reafirmando el estado, no con un hueco

- **WHEN** una conexión pierde notificaciones por no leerlas al ritmo en que se emiten
- **THEN** el daemon vuelve a afirmar el estado de cada sesión conocida a esa conexión
- **AND** el cliente queda con estado válido sin haber pedido nada ni haber advertido el hueco

#### Scenario: La notificación no lleva contenido del proyecto

- **WHEN** se examina el contenido de una notificación de estado
- **THEN** lleva identificador, raíz, estado, instante, conteo de permisos en espera y modo de autonomía, y nada más
- **AND** no lleva instrucción, ni título, ni texto del turno

#### Scenario: Otro cliente ve al instante una sesión sin preguntas

- **WHERE** dos clientes están conectados y uno no abrió ni observa la sesión
- **WHEN** el otro la pone sin preguntas, y cuando el modo termina
- **THEN** el primero SHALL recibir cada vez una notificación de estado con el modo que rige
