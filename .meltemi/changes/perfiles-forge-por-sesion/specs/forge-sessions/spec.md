## ADDED Requirements

### Requirement: El perfil pertenece a una sesión

El IDE SHALL resolver un perfil instalado antes de abrir la sesión y asociar su bloqueo únicamente cuando el harness confirma que lo recibió.

#### Scenario: Dos sesiones de un proyecto

- **WHEN** se abre A con un perfil editorial y B con una variante
- **THEN** el compositor permite elegir el bloqueo de B
- **AND** reanudar A solicita el bloqueo, la identidad y la conexión de Diagrams originales

#### Scenario: Falla la activación

- **WHEN** Claude anuncia un plugin diferente, otro identificador nativo o una conexión de Diagrams fallida
- **THEN** el IDE detiene la sesión y Forge conserva las asociaciones anteriores

### Requirement: El diagrama se puede recuperar

Una sesión SHALL conservar la fuente de entrada congelada y permitir guardar y consultar una revisión de salida con su representación SVG.

#### Scenario: El archivo cambia después del trabajo

- **WHEN** otra sesión modifica el archivo compartido
- **THEN** el IDE abre la fuente y la vista previa guardadas con la sesión seleccionada
- **AND** una huella diferente o la pérdida del acceso a una versión privada impiden abrir el dibujo histórico
