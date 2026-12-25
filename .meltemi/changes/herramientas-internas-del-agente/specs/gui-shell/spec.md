# gui-shell — delta

## ADDED Requirements

### Requirement: Lo que pasa por ser interno se dice en la conversación

La fila de una herramienta que el daemon concedió por ser interna del agente SHALL
decir que no se preguntó y por qué, con palabras del idioma de la superficie y el
nombre del agente. El menú de autonomía del compositor SHALL decir en qué modos
pasan las herramientas internas. WHILE la sesión pregunta todo, la petición de una
herramienta interna SHALL decir que lo es y qué no toca, y NO SHALL ofrecer regla.

#### Scenario: Una herramienta interna concedida dice por qué no se preguntó
- **WHEN** el daemon concede una herramienta por ser interna
- **THEN** su fila SHALL decir que pasó sin preguntar por ser una herramienta interna del agente
- **AND** NO SHALL mostrar el identificador de la procedencia

#### Scenario: Pregunta todo explica la herramienta interna
- **WHILE** la sesión corre en «Pregunta todo»
- **WHEN** espera una herramienta que el daemon declara interna
- **THEN** la petición SHALL decir que es interna y que no toca archivos, comandos ni red

#### Scenario: El menú de autonomía nombra las herramientas internas
- **WHEN** se abre la lista de autonomía
- **THEN** «Según tus reglas» SHALL decir que las herramientas internas del agente pasan
- **AND** «Pregunta todo» SHALL decir que también pregunta por ellas
