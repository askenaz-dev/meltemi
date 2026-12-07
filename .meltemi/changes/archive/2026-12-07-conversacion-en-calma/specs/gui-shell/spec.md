# gui-shell — delta

## ADDED Requirements

### Requirement: Una herramienta se lee en una fila

En la conversación, cada llamada a herramienta SHALL ocupar una sola fila desde que
se anuncia hasta que termina, con su estado dicho por glifo y palabra, y SHALL
nombrar la herramienta y aquello sobre lo que actúa. El identificador de la llamada
NO SHALL mostrarse en la conversación. Una herramienta que falla SHALL decir que
falló y el motivo que el agente dio.

#### Scenario: Una herramienta con permiso sigue siendo una fila

- **WHEN** una llamada a herramienta pide permiso, se decide y termina
- **THEN** la conversación SHALL mostrar una sola fila para ella con su estado final
- **AND** NO SHALL mostrar el identificador de la llamada

#### Scenario: El fallo dice su motivo

- **WHEN** una herramienta termina en fallo con un motivo
- **THEN** su fila SHALL decir que falló y ese motivo

### Requirement: El permiso se lee con la herramienta que lo pidió

Una petición de permiso SHALL mostrarse junto a la herramienta que la provocó cuando
esta está a la vista. Mientras espera una decisión SHALL ofrecer sus opciones; una
vez resuelta SHALL reducirse a una línea con su resultado y quién la decidió, con la
regla que la resolvió accesible en palabras. Una petición cuyo contenido difiere del
de la herramienta SHALL nombrarlo.

#### Scenario: Un permiso decidido por una regla ocupa una línea

- **WHEN** una regla resuelve el permiso de una herramienta
- **THEN** la conversación SHALL mostrar el resultado y que lo decidió una regla, en
  una línea junto a la herramienta
- **AND** el turno del agente NO SHALL partirse

#### Scenario: Un permiso pendiente ofrece sus opciones

- **WHILE** un permiso espera una decisión
- **THEN** la conversación SHALL mostrar la petición con sus opciones

### Requirement: Los eventos de sistema se dicen en palabras

La conversación SHALL nombrar los eventos de sistema conocidos con palabras del
idioma de la superficie, sin su nombre de contrato ni su contenido crudo. Los que
solo describen la sesión SHALL reunirse en un desplegable plegado. Un evento de tipo
desconocido SHALL conservar su nombre crudo y su posición. Los errores, los cierres y
los avisos de algo no entregado NO SHALL plegarse.

#### Scenario: La apertura de la sesión ocupa una línea

- **WHEN** una sesión registra los hechos de su apertura
- **THEN** la conversación SHALL reunirlos en un desplegable plegado

#### Scenario: Un error nunca se pliega

- **WHEN** la sesión registra un error o un servidor no entregado
- **THEN** la conversación SHALL mostrarlo en su posición, fuera de todo desplegable

#### Scenario: El log de operador conserva todo

- **WHEN** el usuario pasa al log de operador
- **THEN** SHALL ver cada evento con su nombre y su contenido completos

### Requirement: Un título largo termina en su sitio

El título de una sesión SHALL recortarse dentro de la pestaña, de la fila de la barra
lateral y de la cabecera que lo muestran, y NO SHALL pintarse sobre lo que tienen al
lado.

#### Scenario: El título no invade la vista

- **WHEN** el título de una sesión abierta no cabe en su pestaña ni en su fila
- **THEN** SHALL recortarse dentro de ellas
