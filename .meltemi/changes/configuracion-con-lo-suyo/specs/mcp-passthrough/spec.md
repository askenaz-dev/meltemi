# mcp-passthrough — delta

## ADDED Requirements

### Requirement: Una configuración declara qué servidores no entrega

Una configuración SHALL poder nombrar los servidores MCP declarados por el usuario
que sus sesiones no reciben por defecto. Una configuración que no nombra ninguno
SHALL entregar todos los declarados, incluidos los que se declaren después. Un nombre
que no corresponde a ningún servidor declarado SHALL diagnosticarse y NO SHALL
impedir que la sesión arranque.

#### Scenario: Un servidor apagado en la configuración no llega a sus sesiones

- **WHERE** una configuración nombra un servidor entre los que no entrega
- **WHEN** arranca una sesión con ella sin elegir servidores
- **THEN** la creación de sesión NO SHALL incluir ese servidor
- **AND** SHALL incluir los demás servidores declarados

#### Scenario: Sin lista la configuración entrega todos los declarados

- **WHERE** una configuración no nombra ningún servidor
- **WHEN** el usuario declara un servidor nuevo y arranca una sesión con ella
- **THEN** la creación de sesión SHALL incluir el servidor nuevo

#### Scenario: Otra configuración del mismo agente conserva el servidor

- **WHERE** una configuración de un agente no entrega un servidor
- **WHEN** arranca una sesión con otra configuración del mismo agente
- **THEN** la creación de sesión SHALL incluir ese servidor
