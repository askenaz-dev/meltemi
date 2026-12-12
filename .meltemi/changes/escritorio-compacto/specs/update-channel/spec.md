## ADDED Requirements

### Requirement: E7 Preparación autorizada al salir

El escritorio SHALL ofrecer la preparación opcional del instalador únicamente para el MSI independiente de Windows y la aplicación de macOS distribuida mediante DMG. La preferencia SHALL estar desactivada por defecto.

#### Scenario: Salida segura

- **WHEN** se autorizó la preparación, existe una versión nueva y el estado local confirma inactividad al cerrar
- **THEN** el cliente SHALL solicitar únicamente el instalador del escritorio, verificarlo y dejar la instalación final al usuario.

#### Scenario: Canal o estado incompatible

- **WHEN** la instalación pertenece a Forge, a un gestor externo o a una compilación desde fuente, o la sesión es remota o de estado desconocido
- **THEN** el cliente SHALL omitir la preparación automática.

#### Scenario: Trabajo pendiente

- **WHEN** una sesión continúa viva, existe una decisión pendiente, un borrador, un archivo sin guardar o una actualización en curso
- **THEN** el cierre SHALL respetar las protecciones existentes y omitir cualquier lanzamiento automático adicional.

#### Scenario: Revocación

- **WHEN** se desactiva la preferencia o se bloquean las consultas automáticas
- **THEN** el siguiente cierre SHALL omitir toda preparación automática.

### Requirement: E8 Integridad y recuperación durante la salida

El host SHALL volver a comprobar el canal y la versión, aplicar las verificaciones de integridad y de procedencia existentes y evitar intentos simultáneos.

#### Scenario: Fallo de verificación o descarga

- **WHEN** el archivo falla su comprobación, la descarga se interrumpe o la versión ya está instalada
- **THEN** el cliente SHALL impedir la apertura del instalador y ofrecer una salida recuperable sin modificar la instalación.

#### Scenario: Doble cierre o actividad sobrevenida

- **WHEN** el usuario repite el cierre o aparece una sesión mientras se prepara la actualización
- **THEN** el cliente SHALL evitar una segunda descarga y suspender la entrega al sistema si ya no se cumple la condición de inactividad.

## MODIFIED Requirements

### Requirement: Nada se instala sin que el usuario lo pida

El cliente SHALL exigir una elección manual de actualización o una autorización explícita y revocable para preparar el instalador del escritorio al salir. La instalación del escritorio SHALL conservar la confirmación final del sistema. El núcleo SHALL respetar las sesiones activas.

#### Scenario: El aviso no actualiza

- **WHEN** se muestra el aviso de una versión nueva
- **THEN** el aviso por sí solo NO SHALL descargar ni instalar archivos.

#### Scenario: Una sesión viva detiene la actualización del núcleo

- **WHEN** se solicita manualmente actualizar el núcleo con sesiones vivas
- **THEN** el cliente SHALL nombrar las sesiones afectadas y esperar confirmación antes de detener el daemon.

#### Scenario: La preferencia de consulta no autoriza descargas

- **WHEN** se migra una configuración anterior que sólo habilitaba la búsqueda automática
- **THEN** la preparación al salir SHALL permanecer desactivada hasta que el usuario la elija expresamente.
