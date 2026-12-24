# own-adapters — delta

## MODIFIED Requirements

### Requirement: Sesión headless de eventos JSON como sesión ACP
El adaptador del dialecto de sesión headless SHALL pilotar el CLI oficial
en su modo documentado de sesión con eventos JSON delimitados por líneas y
mapear esos eventos a la sesión ACP en streaming, incluidos los deltas
parciales y los transcripts de subagentes cuando el CLI los ofrezca.

El adaptador SHALL leer en el evento inicial la fuente de credenciales que el
CLI anuncia y SHALL compararla con el acceso que la sesión declara: la cuenta
ya iniciada, o una clave de API. Sin acceso declarado SHALL regir el de la
cuenta ya iniciada. WHEN lo anunciado no corresponde a lo declarado, el
adaptador MUST rehusar con diagnóstico y remedio que nombren ambos, antes de
mapear evento alguno del turno; MUST NOT continuar en silencio con un acceso
distinto del declarado, en ninguno de los dos sentidos. WHEN el CLI no anuncia
su fuente de credenciales, la sesión SHALL correr y el silencio SHALL quedar en
el registro. El adaptador MUST NOT inyectar, leer ni persistir credencial
alguna, y el nombre de la fuente anunciada SHALL acotarse antes de registrarse.

La proyección MCP vigente de la sesión SHALL entregarse al CLI por su
canal de configuración documentado, y la reanudación de sesión del CLI
SHALL mapearse a la carga de sesión ACP.

#### Scenario: Eventos de sesión mapeados en streaming
- **WHEN** el CLI pilotado emite eventos de sesión, incluidos deltas parciales
- **THEN** la sesión ACP SHALL reflejarlos como actualizaciones en streaming
- **AND** los transcripts de subagentes que el CLI emita SHALL conservarse en la sesión

#### Scenario: Rehúso ante modo que exige clave de API
- **WHERE** la sesión declara la cuenta ya iniciada, o no declara acceso
- **IF** el CLI indica que operará con una clave de API en lugar de la sesión iniciada
- **THEN** el adaptador SHALL rehusar con diagnóstico y remedio
- **AND** SHALL NOT inyectar credencial alguna ni continuar en silencio

#### Scenario: Una sesión que declara clave de API corre con una
- **WHERE** la sesión declara clave de API
- **WHEN** el CLI anuncia que operará con una clave
- **THEN** el turno SHALL correr
- **AND** el registro SHALL decir el acceso declarado y el nombre de la fuente anunciada

#### Scenario: Clave declarada y sesión iniciada anunciada rehúsa
- **WHERE** la sesión declara clave de API
- **IF** el CLI anuncia que operará con la sesión iniciada
- **THEN** el adaptador SHALL rehusar con un diagnóstico que nombre lo declarado y lo anunciado
- **AND** ningún evento del turno SHALL mapearse a la sesión

#### Scenario: Fuente de credenciales no anunciada corre y queda anotada
- **WHEN** el evento inicial no anuncia la fuente de credenciales
- **THEN** el turno SHALL correr
- **AND** el registro SHALL decir que el CLI no la anunció

#### Scenario: Proyección MCP entregada al CLI
- **WHEN** la sesión tiene perfiles MCP proyectados
- **THEN** el adaptador SHALL entregarlos al CLI por su canal de configuración documentado
- **AND** las herramientas MCP SHALL quedar disponibles dentro de la sesión pilotada

#### Scenario: Reanudación mapeada a la sesión ACP
- **WHEN** el daemon solicita cargar una sesión previa del adaptador
- **THEN** el adaptador SHALL reanudar la sesión correspondiente del CLI pilotado
- **AND** el ámbito de la reanudación SHALL quedar acotado al directorio del proyecto y sus worktrees
