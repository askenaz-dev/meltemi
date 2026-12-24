# tui-shell — delta

## MODIFIED Requirements

### Requirement: Modelo de vistas y chrome persistente
El shell interactivo SHALL presentar un chrome persistente no enfocable que
enmarca cuatro vistas de primer nivel (Conversaciones, Método, Permisos, Flota),
un único nivel de drill-in y una capa de overlays (paleta `:`, ayuda `?`). El
header y el footer del chrome MUST permanecer visibles en toda vista y overlay.
Una sesión que pasa a estado `ended` durante la ejecución actual MUST permanecer
temporalmente accesible en la tabla de Conversaciones, no desaparecer de
inmediato; la inspección de su registro persistente es interior de #8. Los
nombres de las vistas SHALL ser los mismos que en el escritorio, y sus teclas NO
SHALL cambiar.

#### Scenario: Aterrizaje con daemon y sesiones
- **WHEN** se entra al modo interactivo con el daemon accesible y al menos una sesión
- **THEN** el shell SHALL mostrar la vista Conversaciones como vista de aterrizaje
- **AND** el chrome SHALL mostrar estado del daemon, ámbito de proyecto y el indicador de la bandeja de permisos

#### Scenario: Drill-in con breadcrumb
- **WHEN** el usuario pulsa Enter sobre una fila de la vista Conversaciones
- **THEN** el shell SHALL abrir la vista de detalle Sesión como drill-in
- **AND** el header SHALL reflejar la ruta y la profundidad mediante un breadcrumb

#### Scenario: Sesión finalizada sigue accesible
- **WHEN** una sesión pasa al estado `ended` mientras el usuario está en otra vista
- **THEN** el shell SHALL retenerla temporalmente en la tabla de Conversaciones marcada como finalizada
- **AND** SHALL NOT hacerla desaparecer de inmediato sin recurso

#### Scenario: La vista del método se llama Método
- **WHEN** la persona pulsa la tecla de la segunda vista
- **THEN** el shell SHALL abrir la vista de specs y changes con el nombre Método
