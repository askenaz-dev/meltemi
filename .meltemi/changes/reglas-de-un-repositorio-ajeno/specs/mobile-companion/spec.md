# mobile-companion — delta

## ADDED Requirements

### Requirement: El teléfono dice que una regla espera en el equipo

Una petición en el compañero que una regla sin aceptar del proyecto habría
concedido SHALL decirlo, y SHALL decir que se acepta en el equipo. El compañero NO
SHALL ofrecer revisar ni aceptar las reglas que trae un proyecto. SHALL seguir
ofreciendo decidir la petición y crear la regla que el daemon propone para ella.

#### Scenario: El teléfono explica por qué pregunta y no acepta
- **WHEN** llega al teléfono una petición que una regla sin aceptar habría concedido
- **THEN** SHALL decir que una regla del proyecto la permitiría y que se acepta en el equipo
- **AND** NO SHALL ofrecer aceptar las reglas del proyecto
