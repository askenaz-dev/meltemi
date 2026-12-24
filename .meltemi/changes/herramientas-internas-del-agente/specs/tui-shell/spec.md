# tui-shell — delta

## ADDED Requirements

### Requirement: El terminal dice cuándo una herramienta es interna

La conversación de la TUI SHALL decir, junto a una herramienta concedida por ser
interna del agente, que pasó sin preguntar y por qué. La bandeja SHALL decir que
una petición es de una herramienta interna cuando el daemon lo declara. Las dos
SHALL usar símbolo con gemelo ASCII y palabra.

#### Scenario: La conversación del terminal dice la procedencia interna
- **WHEN** el daemon concede una herramienta por ser interna
- **THEN** la conversación SHALL decir que pasó sin preguntar por ser interna

#### Scenario: La bandeja marca la herramienta interna que espera
- **WHILE** la sesión corre en modo manual
- **WHEN** la petición elegida es de una herramienta interna
- **THEN** la bandeja SHALL decirlo junto a su nombre
