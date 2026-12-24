# gui-shell — delta

## ADDED Requirements

### Requirement: Sin preguntas se activa con su advertencia y se ve siempre

La lista de autonomía del compositor SHALL ofrecer el modo sin preguntas
separado de los demás, y elegirlo SHALL abrir una advertencia antes de cambiar
nada. La advertencia SHALL decir con palabras qué hará el agente sin pedir
permiso, cuántas reglas de denegación siguen valiendo, si la sesión tiene punto
de restauración y qué deshace, que las preguntas del agente siguen llegando y
que el modo sigue concediendo con la ventana cerrada. SHALL dejar elegir entre
el turno y la sesión, con el turno elegido. El foco SHALL empezar en cancelar,
Enter NO SHALL activar, y una pulsación en el primer medio segundo NO SHALL
contar.

Mientras el modo rija, el compositor SHALL decirlo con icono, palabra y alcance;
la fila de la conversación en la barra lateral y la barra de estado SHALL
decirlo también; y cada llamada concedida SHALL nombrar el modo. Nada de ello
SHALL animarse ni depender solo del color. Salir SHALL ser un gesto sin
confirmación, y la lista SHALL ofrecer primero el modo anterior.

Al salir del modo, la conversación SHALL mostrar una línea con el recuento que
el daemon compuso y un acceso al registro de ese tramo. WHERE el recuento nombra
archivos que gobiernan al agente, la línea SHALL nombrarlos.

#### Scenario: Elegir el modo no lo activa todavía

- **WHEN** la persona elige sin preguntas en la lista de autonomía
- **THEN** SHALL abrirse la advertencia
- **AND** la sesión SHALL conservar su modo hasta que la persona confirme

#### Scenario: La advertencia dice si hay punto de restauración

- **WHERE** la carpeta de la sesión no tiene punto de restauración
- **WHEN** se abre la advertencia
- **THEN** SHALL decir que lo que el agente borre no se podrá deshacer desde Meltemi

#### Scenario: Enter no activa

- **WHEN** la advertencia se abre y la persona pulsa Enter
- **THEN** la advertencia SHALL cerrarse sin cambiar el modo

#### Scenario: El modo se ve en tres sitios

- **WHILE** una sesión corre sin preguntas
- **THEN** su compositor, su fila en la barra lateral y la barra de estado SHALL decirlo con palabra

#### Scenario: Se sale con un gesto

- **WHEN** la persona abre la lista de autonomía de una sesión sin preguntas
- **THEN** la primera opción SHALL ser volver al modo anterior
- **AND** elegirla NO SHALL pedir confirmación

#### Scenario: El final del turno deja su cuenta

- **WHERE** el modo se activó hasta el final del turno
- **WHEN** el turno termina
- **THEN** el compositor SHALL mostrar el modo anterior
- **AND** la conversación SHALL mostrar cuántas llamadas concedió y de qué clase

#### Scenario: El lanzador lo ofrece con la misma advertencia

- **WHEN** la persona elige sin preguntas en el lanzador de una sesión nueva y confirma la advertencia
- **THEN** la sesión SHALL arrancarse en ese modo, con el alcance elegido y la declaración
- **AND** el lanzador NO SHALL conservar el modo para el arranque siguiente

#### Scenario: Retomar dice que ya no rige

- **WHEN** la persona retoma una conversación que corría sin preguntas
- **THEN** la conversación SHALL decir en qué modo está ahora
