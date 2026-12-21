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
