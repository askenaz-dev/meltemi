# mobile-companion — delta

## ADDED Requirements

### Requirement: Sin preguntas desde el teléfono pide dos pasos

El compañero SHALL ofrecer el modo sin preguntas al final de la lista de
autonomía de una sesión viva. Elegirlo SHALL mostrar la advertencia completa,
con el alcance por elegir, y activarlo SHALL pedir una segunda pulsación sobre
un control que nombre el modo. Mientras rija, la sesión SHALL decirlo en su
cabecera y en la lista de sesiones, con icono y palabra. Salir SHALL ser
inmediato. Al salir, el compañero SHALL mostrar el recuento.

#### Scenario: Una pulsación no basta

- **WHEN** la persona elige sin preguntas y pulsa activar una vez
- **THEN** la sesión SHALL conservar su modo hasta la segunda pulsación

#### Scenario: Salir es inmediato

- **WHEN** la persona pasa una sesión sin preguntas a «Edita solo»
- **THEN** el compañero NO SHALL pedir confirmación

#### Scenario: La lista de sesiones lo marca

- **WHILE** una sesión corre sin preguntas
- **THEN** su fila en la lista SHALL decirlo con icono y palabra
