# tui-shell — delta

## ADDED Requirements

### Requirement: El terminal dice cuándo una herramienta es interna

La conversación de la TUI SHALL decir, junto a una herramienta concedida por ser
interna del agente, que pasó sin preguntar y por qué. La bandeja SHALL decir que
una petición es de una herramienta interna cuando el daemon lo declara. Las dos
SHALL usar símbolo con gemelo ASCII y palabra. En la bandeja la marca SHALL ir
antes de la clase y del título de la petición, que escribe el agente, y los dos
SHALL dibujarse sin el símbolo de la marca.

#### Scenario: La conversación del terminal dice la procedencia interna
- **WHEN** el daemon concede una herramienta por ser interna
- **THEN** la conversación SHALL decir que pasó sin preguntar por ser interna

#### Scenario: La bandeja marca la herramienta interna que espera
- **WHILE** la sesión corre en modo manual
- **WHEN** la petición elegida es de una herramienta interna
- **THEN** la bandeja SHALL decirlo junto a su nombre

#### Scenario: Un título no dibuja la marca de la bandeja
- **WHEN** espera una petición que el daemon no declara interna y cuyo título trae el símbolo y la palabra de la marca
- **THEN** la bandeja NO SHALL mostrar la marca donde la pone el daemon
- **AND** el símbolo del título SHALL mostrarse escapado
