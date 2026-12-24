# session-history — delta

## ADDED Requirements

### Requirement: Lo que una conversación lleva persiste con ella

Los metadatos de cada sesión SHALL registrar los servidores MCP elegidos, si entran
los propios del agente y las skills añadidas, y el listado por contrato SHALL
exponerlos. WHERE el índice falte, MUST reconstruirse desde los eventos del registro.
Lo guardado SHALL ser nombres, orígenes y huellas; MUST NOT contener el comando
resuelto de un servidor, el valor de variable alguna ni el contenido de una skill.

#### Scenario: La elección sobrevive a un reinicio del daemon

- **WHERE** una conversación en pausa dejó fuera un servidor
- **WHEN** el daemon se reinicia y la conversación se retoma
- **THEN** el tramo nuevo SHALL arrancar sin ese servidor

#### Scenario: La elección se reconstruye desde el registro

- **WHEN** el índice de sesiones falta y el registro conserva con qué arrancó la sesión
- **THEN** los servidores y las skills de la sesión SHALL reconstruirse desde él

#### Scenario: El listado no lleva valores ni contenido

- **WHEN** una sesión con servidores y skills elegidos se lista
- **THEN** la respuesta SHALL llevar sus nombres y orígenes
- **AND** SHALL NOT incluir valores de entorno ni el texto de una skill
