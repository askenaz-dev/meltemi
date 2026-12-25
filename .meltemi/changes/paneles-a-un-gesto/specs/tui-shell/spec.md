# tui-shell — delta

## ADDED Requirements

### Requirement: Los cambios de una sesión se leen en el shell

La vista de una sesión SHALL ofrecer, con una tecla anunciada en el pie, la
lista de archivos que la sesión cambió y el diff del elegido, con la misma
lectura que el tablero de carrera. SHALL decir desde cuándo compara y SHALL
decir con palabras cuándo no hay punto de restauración.

#### Scenario: La tecla abre los cambios

- **WHEN** la persona pulsa la tecla de cambios en la vista de una sesión
- **THEN** el shell SHALL listar los archivos cambiados con su clase y sus cuentas

#### Scenario: Sin punto de restauración se dice en el shell

- **WHERE** la sesión no tiene punto de restauración
- **WHEN** la persona abre los cambios
- **THEN** el shell SHALL decirlo y listar lo que el agente tocó
