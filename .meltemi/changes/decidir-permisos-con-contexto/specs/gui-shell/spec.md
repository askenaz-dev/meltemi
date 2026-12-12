## ADDED Requirements

### Requirement: Acceso directo al permiso desde Sesiones

Una fila de sesión bloqueada por permiso SHALL ofrecer revisar ese permiso
desde su acción principal. Los conteos de sesiones SHALL indicar su alcance.

#### Scenario: Dos sesiones esperan un permiso

- **WHEN** el usuario elige revisar el permiso de una sesión
- **THEN** la bandeja enfoca la revisión y muestra únicamente la petición de la fila seleccionada, si sigue pendiente
- **AND** ofrece regresar a la bandeja completa
