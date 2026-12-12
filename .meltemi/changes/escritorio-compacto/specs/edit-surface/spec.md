## ADDED Requirements

### Requirement: E2 Edición contextual del contenido activo

Los comandos de Edición SHALL actuar sobre el campo editable de origen y respetar el historial de CodeMirror y el del borrador.

#### Scenario: Deshacer y rehacer

- **WHEN** el usuario escribe, abre Edición, deshace y rehace
- **THEN** el mismo documento SHALL recuperar el texto original y luego la edición sin enviar mensajes.

#### Scenario: Portapapeles y selección

- **WHEN** se selecciona texto y se invoca cortar, copiar, pegar o seleccionar todo
- **THEN** la operación SHALL afectar sólo al destino visible correcto y respetar las restricciones del sistema.
- **AND** si el pegado se deniega, la interfaz SHALL indicar el atajo disponible sin modificar otro campo.

### Requirement: E3 Apertura y guardado protegidos

Archivo SHALL abrir archivos del proyecto y guardar las ediciones mediante las operaciones existentes del daemon.

#### Scenario: Abrir desde el chat

- **WHEN** se pulsa Ctrl+P desde el campo de escritura
- **THEN** el editor SHALL abrir la búsqueda de archivos del proyecto conservando el borrador.

#### Scenario: Guardar todo con bloqueo

- **WHEN** se solicita guardar varios archivos y el daemon requiere confirmación para uno
- **THEN** el editor SHALL detenerse en ese archivo sin confirmar automáticamente ni limpiar sus cambios pendientes.

#### Scenario: Navegación cancelada

- **WHEN** se solicita otra vista con cambios sin guardar y se cancela la salida
- **THEN** el editor SHALL conservar la pestaña y el contenido modificado.
