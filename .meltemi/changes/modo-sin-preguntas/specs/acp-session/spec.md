# acp-session — delta

## ADDED Requirements

### Requirement: El tramo sin preguntas queda escrito de principio a fin

El registro de una sesión SHALL contener la entrada al modo sin preguntas con el
modo anterior, hasta cuándo se pidió y el cliente que declaró la advertencia, y
la salida con su causa —la persona, el final del turno o el final de la sesión—
y el recuento de lo concedido. Cada decisión tomada dentro del tramo SHALL
nombrar el modo, como ya hace con los demás. Lo compone el daemon, de modo que
toda superficie lea lo mismo.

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
