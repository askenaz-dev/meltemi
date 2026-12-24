# gui-shell — delta

## ADDED Requirements

### Requirement: El panel ofrece un chat lateral

El panel lateral SHALL ofrecer un chat lateral: una segunda conversación con un
agente, con su propio compositor, junto a la principal y sin interrumpirla.
Antes de la primera pregunta la persona SHALL poder elegir el agente y la
configuración, con los de la principal por defecto, y el contexto con que nace.
La cabecera del lateral SHALL decir con palabras qué contexto se aplicó, y WHERE
se pidió el historial y se aplicó un resumen SHALL decir por qué. El resumen
enviado SHALL poder leerse. El compositor del lateral SHALL decir que pregunta
antes de tocar y NO SHALL ofrecer un modo de autonomía. Una petición de permiso
del lateral SHALL contestarse en su propio compositor, y la bandeja SHALL
nombrarla como lateral de su conversación.

El lateral NO SHALL aparecer como una conversación propia en la barra lateral:
la fila de su principal SHALL marcar cuántos tiene. Cerrar su pestaña NO SHALL
borrarlo, y el panel SHALL ofrecer los anteriores. La persona SHALL poder llevar
una respuesta o una selección del lateral al compositor de la principal, sin
enviarla, y convertir el lateral en una conversación.

#### Scenario: Preguntar no interrumpe

- **WHILE** la conversación principal tiene un turno en curso
- **WHEN** la persona envía una pregunta en el chat lateral
- **THEN** la principal SHALL seguir mostrando su turno en curso
- **AND** la pregunta NO SHALL aparecer en la conversación principal

#### Scenario: El contexto se dice con palabras

- **WHEN** un lateral nace con un resumen
- **THEN** su cabecera SHALL decir que nació con un resumen de la conversación
- **AND** el resumen SHALL poder leerse desde ahí

#### Scenario: Se dice cuándo no pudo bifurcar

- **WHERE** la persona pidió el historial y el agente no puede bifurcar
- **THEN** el lateral SHALL decir que se envió un resumen y por qué

#### Scenario: El permiso del lateral se contesta en el lateral

- **WHEN** el lateral pide editar un archivo
- **THEN** la pregunta SHALL aparecer en el compositor del lateral
- **AND** el compositor de la principal NO SHALL mostrarla

#### Scenario: Llevar al compositor no envía

- **WHEN** la persona lleva una respuesta del lateral al compositor de la principal
- **THEN** el texto SHALL quedar en ese compositor como una cita
- **AND** ningún mensaje SHALL enviarse

#### Scenario: El lateral cuelga de su conversación

- **WHEN** una conversación tiene un lateral
- **THEN** la barra lateral NO SHALL listarlo como conversación
- **AND** la fila de la principal SHALL marcar que tiene uno

#### Scenario: Convertirlo lo lleva a la barra

- **WHEN** la persona convierte el lateral en conversación
- **THEN** SHALL aparecer en la barra lateral como una conversación
- **AND** su compositor SHALL ofrecer la autonomía
