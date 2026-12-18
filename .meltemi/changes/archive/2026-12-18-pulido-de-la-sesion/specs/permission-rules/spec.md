# permission-rules — delta

## ADDED Requirements

### Requirement: La salida de un vencido también es un cambio

Cuando una petición vencida deja de formar parte de la cola, el daemon SHALL
notificarlo a los clientes conectados como cualquier otro cambio, aunque nada más
ocurra.

#### Scenario: Un vencido que sale de la cola se notifica

- **WHEN** pasa el margen durante el que una petición vencida sigue visible
- **THEN** cada cliente SHALL recibir la cola sin ella
- **AND** ningún contador SHALL seguir contándola
