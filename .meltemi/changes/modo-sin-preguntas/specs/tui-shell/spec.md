# tui-shell — delta

## ADDED Requirements

### Requirement: Sin preguntas desde el shell pide confirmación

La lista de autonomía del shell SHALL ofrecer el modo sin preguntas separado de
los demás. Elegirlo SHALL mostrar la misma advertencia que el escritorio, con el
alcance por elegir y cancelar como opción por defecto. Mientras rija, la
cabecera de la sesión SHALL decirlo con símbolo, su gemelo ASCII y palabra, y la
lista de sesiones SHALL marcarla. Al salir, el shell SHALL mostrar el recuento.

#### Scenario: Enter cancela

- **WHEN** la persona elige sin preguntas y pulsa Enter en la confirmación
- **THEN** la sesión SHALL conservar su modo

#### Scenario: La cabecera lo dice sin color

- **WHILE** una sesión corre sin preguntas
- **THEN** su cabecera SHALL decirlo con símbolo y palabra
- **AND** con `NO_COLOR` SHALL leerse igual

#### Scenario: El recuento llega al terminar el turno

- **WHERE** el modo se activó hasta el final del turno
- **WHEN** el turno termina
- **THEN** el shell SHALL mostrar cuántas llamadas concedió y de qué clase
