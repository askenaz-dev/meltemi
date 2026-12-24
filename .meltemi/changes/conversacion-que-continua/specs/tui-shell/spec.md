# tui-shell — delta

## ADDED Requirements

### Requirement: El terminal lista conversaciones y las continúa

La vista de sesiones del shell SHALL mostrar una fila por conversación, con su estado
en glifo y palabra, y la pausa con su glifo, su gemelo ASCII y su palabra. Su flujo de
dirección SHALL ofrecerse sobre una conversación en pausa como sobre una viva, y el
pie SHALL decir, antes de pulsar nada, qué hará `Enter`: retomar, reintentar o
continuar con un informe. WHERE la continuación es con informe, una tecla anunciada en
el pie SHALL mostrarlo antes de enviar. El shell NO SHALL decidir por su cuenta la
continuación: SHALL mostrar la que el daemon declara.

#### Scenario: Una conversación en pausa se lista con su glifo
- **WHEN** la lista muestra una conversación sin proceso
- **THEN** su fila SHALL decir «en pausa» con su glifo
- **AND** en modo ASCII SHALL usar el gemelo de ese glifo

#### Scenario: El pie dice qué hará Enter
- **WHEN** el cursor está sobre una conversación en pausa cuyo agente no anuncia carga
- **THEN** el pie SHALL decir que `Enter` continúa con un informe
- **AND** SHALL anunciar la tecla que lo muestra

#### Scenario: Retomar desde el terminal sigue en la misma fila
- **WHEN** se dirige una conversación en pausa desde el shell
- **THEN** la fila SHALL pasar a trabajando sin que aparezca otra

### Requirement: El hilo del terminal marca cada pausa y cada fallo

El drill-in de una conversación SHALL mostrar el hilo de todos sus tramos, con una
línea en cada pausa que diga desde cuándo, por qué y cómo continuó, con el día cuando
no es el de hoy. Un fallo SHALL decirse con palabras, en el idioma de la interfaz,
elegidas por la clase y la fase registradas, y una tecla anunciada en el pie SHALL
mostrar el texto que el agente dio. Una instrucción no enviada SHALL decirse como tal,
y una tecla SHALL reenviarla.

#### Scenario: El drill-in muestra los tramos en un hilo
- **WHEN** se abre una conversación de dos tramos
- **THEN** el transcript SHALL mostrar ambos, separados por una línea de pausa con su motivo

#### Scenario: El fallo se lee con palabras en el terminal
- **WHEN** el transcript recibe un error con causa estructurada
- **THEN** SHALL mostrar la frase de esa causa y no el nombre crudo del evento
- **AND** la tecla de detalle SHALL mostrar el texto del agente

#### Scenario: Lo que no salió se reenvía con una tecla
- **WHEN** el transcript muestra una instrucción no enviada y nada posterior se envió
- **THEN** el pie SHALL anunciar la tecla que la reenvía

## MODIFIED Requirements

### Requirement: Pérdida de daemon durante una sesión en vivo
El shell SHALL manejar de forma honesta la caída del daemon mientras el drill-in de
Sesión muestra un turno en streaming: la región append-only MUST congelarse con una
marca textual de corte y el scrollback previo MUST preservarse. Al reconectar, si la
sesión observada ya no existe, el shell MUST informar que el turno se perdió con la
caída y que la conversación quedó en pausa, y no presentar el transcript como si ese
turno fuera a reanudarse.

#### Scenario: Caída durante el streaming
- **WHEN** el daemon se vuelve inalcanzable mientras el drill-in de Sesión recibe `session/event`
- **THEN** la región append-only SHALL insertar una línea etiquetada de corte y detener el auto-follow
- **AND** el header SHALL elevar la señal de daemon inalcanzable con prioridad máxima

#### Scenario: Reconexión a un daemon sin la sesión
- **WHEN** el bucle de reconexión restablece la conexión y la sesión observada ya no existe
- **THEN** el shell SHALL informar que el turno se perdió al caer el daemon y ofrecer volver a Sesiones
- **AND** SHALL NOT presentar el transcript como si el turno fuera a reanudarse
- **AND** SHALL ofrecer continuar la conversación como cualquier otra en pausa
