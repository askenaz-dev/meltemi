# tui-shell — delta

## ADDED Requirements

### Requirement: Lo que lleva la sesión se elige y se lee desde el terminal

Al arrancar una sesión, la TUI SHALL permitir elegir sus servidores MCP y, donde se
pueden añadir, sus skills, partiendo de lo que la configuración entrega. Un servidor
del proyecto sin aceptar SHALL mostrarse como tal y NO SHALL poder encenderse sin
aceptarlo; aceptar SHALL mostrar el comando entero y pedir confirmación.

La vista de una sesión SHALL ofrecer, con una tecla anunciada en el pie, la lectura de
con qué corre: agente, configuración con su acceso, modelo, esfuerzo, autonomía,
servidores con su origen y su estado, skills con su origen, perfil de Forge y reglas
que rigen. Cada estado SHALL decirse con símbolo y palabra, con su gemelo ASCII.
Cambiar los servidores o las skills de una sesión abierta SHALL decir que rige al
retomar y NO SHALL reiniciar el proceso.

#### Scenario: Arrancar desde el terminal deja fuera un servidor

- **WHEN** la persona desmarca un servidor al arrancar una sesión en la TUI
- **THEN** la sesión SHALL arrancar sin él

#### Scenario: La vista de la sesión dice el estado de cada servidor

- **WHERE** el agente anunció un servidor que no conectó
- **WHEN** se abre la lectura de con qué corre la sesión
- **THEN** ese servidor SHALL mostrarse con símbolo y palabra de que no conectó

#### Scenario: Un cambio desde el terminal dice que rige al retomar

- **WHEN** la persona cambia los servidores de una sesión viva desde la paleta
- **THEN** el shell SHALL decir que el cambio rige al retomar
- **AND** la sesión SHALL seguir viva

#### Scenario: Aceptar desde el terminal muestra el comando

- **WHEN** la persona pide aceptar un servidor del proyecto desde la paleta
- **THEN** el shell SHALL mostrar el comando entero y pedir confirmación
