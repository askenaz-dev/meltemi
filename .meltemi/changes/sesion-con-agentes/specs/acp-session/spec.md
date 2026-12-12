## ADDED Requirements

### Requirement: A5 Procedencia de una reanudación

El evento session_started SHALL admitir resumedFrom como identificador opcional de la sesión de origen.

#### Scenario: Dos inicios concurrentes

- **WHEN** se reanuda una conversación mientras se crea otra sesión
- **THEN** sólo el sucesor SHALL indicar el identificador de la conversación reanudada.

#### Scenario: Compatibilidad histórica

- **WHEN** el cliente lee un registro anterior sin resumedFrom
- **THEN** el registro SHALL seguir siendo válido y la ausencia del campo no implicará parentesco.

### Requirement: A6 Identidad al reanudar

El daemon SHALL resolver el agente, la cuenta y las opciones de arranque originales también sin una instalación de Forge.

#### Scenario: Segunda reanudación

- **WHEN** se vuelve a cargar un hilo compatible después de cambiar los valores por defecto del perfil
- **THEN** el daemon SHALL conservar las opciones iniciales registradas y respetar la restauración nativa del proveedor.

#### Scenario: Cambio de ejecutable

- **WHEN** la cuenta, el agente o el comando con sus argumentos ya no coinciden
- **THEN** el daemon SHALL detener la reanudación antes de pasar el entorno y explicar qué debe revisarse.
