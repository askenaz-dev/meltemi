# tui-shell — delta

## ADDED Requirements

### Requirement: La bandeja del terminal ofrece las reglas del daemon

La bandeja de la TUI SHALL mostrar el comando o el cambio de la petición elegida y
SHALL ofrecer las reglas que el daemon propone para ella: la de sesión con una tecla,
la de proyecto con una confirmación que nombra qué permite y en qué archivo. WHERE no
hay regla, SHALL decir por qué. NO SHALL construir una regla por su cuenta.

#### Scenario: La bandeja no propone la herramienta sola
- **WHEN** la petición elegida es un comando sin propuesta anterior
- **THEN** la regla ofrecida SHALL llevar ese comando

#### Scenario: Sin regla posible se dice la razón
- **WHEN** la petición no trae ni comando ni ruta
- **THEN** la bandeja SHALL decir por qué no ofrece regla

### Requirement: La autonomía se cambia desde el shell

El shell SHALL mostrar la autonomía de la sesión abierta con símbolo y palabra, y
SHALL permitir cambiarla con una tecla anunciada en el pie.

#### Scenario: Cambiar la autonomía de la sesión abierta
- **WHEN** la persona elige otra autonomía en la vista de la sesión
- **THEN** la sesión SHALL seguir viva y el shell SHALL mostrar la nueva
