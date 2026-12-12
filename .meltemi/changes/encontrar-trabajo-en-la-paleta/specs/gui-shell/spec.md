## ADDED Requirements

### Requirement: Acceso al trabajo desde la paleta

La paleta SHALL encontrar sesiones, cambios activos y métodos. Los resultados
de trabajo SHALL identificar su proyecto y abrirse por teclado o ratón.

#### Scenario: Se busca una sesión por su título

- **WHEN** una persona abre la paleta desde un borrador y busca el título de una sesión
- **THEN** ve el proyecto y puede abrir la sesión con Enter
- **AND** Escape conserva el foco del borrador si decide cancelar
