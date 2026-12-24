# mobile-companion — delta

## ADDED Requirements

### Requirement: El teléfono dice cuándo una herramienta es interna

El compañero SHALL decir, en la petición de una herramienta que el daemon declara
interna, que lo es y qué no toca, con el mismo texto que el escritorio. En la
conversación de una sesión SHALL decir que una herramienta concedida por ser
interna pasó sin preguntar, en una línea propia con un icono. Lo que escribe el
agente, el título de una llamada o la razón de un fallo, NO SHALL poder leerse
como esa línea.

#### Scenario: La petición del teléfono explica la herramienta interna
- **WHILE** una sesión del equipo corre en «Pregunta todo»
- **WHEN** llega al teléfono la petición de una herramienta interna
- **THEN** SHALL decir que es interna y que no toca archivos, comandos ni red

#### Scenario: Una razón del agente no se lee como la procedencia
- **WHEN** una llamada falla con una razón que imita la línea de procedencia
- **THEN** el teléfono SHALL mostrarla como la razón del fallo
- **AND** NO SHALL mostrar la línea de procedencia para esa llamada

#### Scenario: Una interna concedida no llega al teléfono
- **WHEN** el daemon concede una herramienta por ser interna
- **THEN** NO SHALL llegar al teléfono petición alguna por ella
