# permission-rules — delta

## ADDED Requirements

### Requirement: La autonomía se puede elegir al continuar

Al dirigir una conversación en pausa, el cliente SHALL poder nombrar la autonomía del
tramo nuevo, incluida la ausencia de modo. WHERE no la nombra, SHALL regir la que la
conversación tenía. La autonomía nombrada SHALL regir desde la primera petición del
tramo, y el registro SHALL contener el modo anterior, el nuevo y el cliente que lo
pidió. WHERE la conversación resulta estar viva y el modo nombrado difiere del
vigente, la dirección MUST rehusarse sin encolar nada y SHALL decir el modo vigente:
ahí la autonomía se cambia con su verbo. WHILE una sesión ya admite instrucciones y
todavía no la gobierna nada, el modo vigente SHALL ser aquel en que se abrió, tanto
para un tramo que continúa como para una sesión recién abierta con `session/start`.
Los flujos de postura fija NO SHALL aceptarlo. Una sesión que abrió un flujo NO SHALL
aceptar un modo nombrado, ni en pausa ni mientras nada la gobierna todavía.

#### Scenario: Bajar la autonomía al retomar rige desde la primera petición
- **WHERE** una conversación quedó en pausa en modo autónomo
- **WHEN** la persona la retoma nombrando el modo manual
- **THEN** la primera edición que el agente pida SHALL escalar a una persona

#### Scenario: El cambio al continuar queda en el registro
- **WHEN** una conversación en semi se retoma nombrando otro modo
- **THEN** el registro del tramo nuevo SHALL contener el modo anterior y el nuevo

#### Scenario: Nombrar otro modo sobre una sesión viva no encola nada
- **WHERE** otro cliente ya retomó la conversación en modo autónomo
- **WHEN** un cliente la dirige nombrando el modo manual
- **THEN** la dirección SHALL rehusarse diciendo el modo vigente
- **AND** la instrucción NO SHALL encolarse

#### Scenario: Quien pierde el turno y nombra otro modo no queda encolado
- **WHEN** dos clientes continúan a la vez una conversación en pausa nombrando modos distintos
- **THEN** uno SHALL abrir el tramo en el modo que nombró
- **AND** el otro SHALL rehusarse diciendo ese modo, sin encolar nada

#### Scenario: Una sesión recién abierta rehúsa otro modo antes de que nada la gobierne
- **WHERE** una sesión se abrió en modo autónomo y su agente aún no arrancó
- **WHEN** un cliente la dirige nombrando el modo manual
- **THEN** la dirección SHALL rehusarse diciendo el modo vigente

#### Scenario: Una sesión de un flujo no admite un modo nombrado
- **WHERE** una sesión la abrió un flujo del método
- **WHEN** un cliente la dirige nombrando un modo
- **THEN** la dirección SHALL rehusarse y NO SHALL abrirse ningún tramo

## MODIFIED Requirements

### Requirement: Una regla decidida rige desde ya

Una regla creada al decidir una petición SHALL regir de inmediato en las sesiones
vivas a las que alcanza, y las peticiones en espera que casan con ella SHALL
resolverse con procedencia de regla. Una regla de sesión SHALL vivir solo en la
memoria del daemon: SHALL seguir vigente en los tramos siguientes de su conversación
mientras el daemon siga vivo, y SHALL terminar con el daemon o al retirarla. El daemon
NO SHALL reconstruir una regla de sesión desde el registro ni desde ningún archivo, y
NO SHALL aplicarla a otra conversación. El tramo siguiente SHALL recibirla solo si corre
como corrió el tramo que la tuvo —el mismo proyecto, la misma carpeta, la misma
configuración del agente y el mismo comando—, según lo que el daemon lanzó y no según
un registro; ante cualquier diferencia SHALL descartarla. Las sesiones de una calle
(`worktree/dispatch`, `sdd/implement`) NO SHALL conservar reglas de sesión entre
tramos. El daemon NO SHALL incorporar a una sesión viva cambios del archivo de reglas
que no pasaron por una decisión. Los flujos de postura fija NO SHALL recibir reglas
vivas.

#### Scenario: La segunda llamada ya no pregunta
- **WHEN** la persona permite `npm test` durante la sesión y el agente lo pide otra vez
- **THEN** SHALL concederse sin escalar

#### Scenario: Lo que esperaba y casa se resuelve
- **WHILE** dos peticiones iguales esperan
- **WHEN** la persona decide una creando una regla
- **THEN** la otra SHALL resolverse por esa regla

#### Scenario: La regla de sesión termina con ella
- **WHEN** la sesión termina y se abre otra conversación en el mismo proyecto
- **THEN** la regla NO SHALL regir en la nueva

#### Scenario: La regla de sesión sobrevive a la pausa
- **WHERE** la persona permitió `npm test` durante la sesión
- **WHEN** la conversación se pausa y se retoma sin que el daemon se reinicie
- **THEN** el agente SHALL poder ejecutar `npm test` sin escalar

#### Scenario: La regla de sesión no sobrevive al daemon
- **WHERE** la persona permitió `npm test` durante la sesión
- **WHEN** el daemon se reinicia y la conversación se retoma
- **THEN** `npm test` SHALL escalar a una persona
- **AND** una línea del registro que nombre esa regla NO SHALL concederla

#### Scenario: Una regla de sesión no pasa a otro proyecto ni a otro comando
- **WHERE** la persona permitió `npm test` durante la sesión
- **WHEN** la conversación continúa en otro proyecto, con otro comando o con otra configuración del agente
- **THEN** `npm test` SHALL escalar a una persona
- **AND** la regla NO SHALL volver en un tramo posterior

#### Scenario: Un archivo de reglas editado a mitad de sesión no concede
- **WHEN** el archivo de reglas del proyecto cambia sin una decisión
- **THEN** las sesiones vivas SHALL seguir con las reglas que tenían
