# mobile-companion — delta

## ADDED Requirements

### Requirement: El teléfono lee con qué corre una sesión

Una sesión abierta en el compañero SHALL ofrecer la lectura de con qué corre: agente,
configuración con su acceso, modelo, esfuerzo, autonomía, servidores MCP con su
origen y su estado, skills con su origen, perfil de Forge y reglas que rigen. SHALL
ser de solo lectura: el compañero NO SHALL ofrecer encender ni apagar servidores o
skills, ni aceptar un servidor que declara un proyecto. Cambiarlos exige relanzar el
agente y no es monitorear, aprobar, revisar ni dirigir. La autonomía SHALL seguir
cambiándose donde el compañero ya la cambia.

#### Scenario: La hoja de la sesión muestra servidores y skills sin interruptores

- **WHEN** la persona abre en el teléfono con qué corre una sesión
- **THEN** SHALL ver cada servidor con su origen y su estado, y cada skill con su origen
- **AND** NO SHALL ofrecerse control alguno para cambiarlos

#### Scenario: El teléfono no acepta un servidor del proyecto

- **WHERE** un proyecto declara un servidor sin aceptar
- **WHEN** se abre en el teléfono con qué corre una sesión de ese proyecto
- **THEN** el servidor SHALL mostrarse como sin aceptar
- **AND** NO SHALL ofrecerse aceptarlo

#### Scenario: Un cambio pendiente se lee en el teléfono

- **WHERE** la conversación tiene cambios que rigen al retomar
- **WHEN** se abre en el teléfono con qué corre
- **THEN** SHALL decir cuántos cambios rigen al retomar
