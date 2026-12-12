## ADDED Requirements

### Requirement: Datos y decisiones vigentes en el compañero

El compañero SHALL distinguir carga, error y datos vigentes para sesiones,
permisos y revisión. Un permiso accionable SHALL mostrar el contexto provisto
por el daemon. Los controles de decisión SHALL quedar inactivos mientras
se envía una opción o cuando la consulta falla.

#### Scenario: Fallan los permisos tras conectar

- **WHEN** el túnel conecta pero falla la lectura de permisos
- **THEN** el compañero muestra un reintento y habilita decisiones solo después de reconciliar la cola

#### Scenario: El usuario toca dos veces una decisión

- **WHEN** una decisión de permiso sigue en curso
- **THEN** los otros toques no envían más decisiones de esa petición

#### Scenario: El permiso identifica la sesión y el alcance

- **WHEN** una petición vigente ofrece una opción puntual y otra persistente
- **THEN** la interfaz muestra la sesión, el proyecto y el agente disponibles y distingue el alcance de ambas opciones
- **AND** el usuario puede ampliar la vista y tocar los controles a 48 píxeles CSS
