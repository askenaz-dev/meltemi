# permission-rules — delta

## ADDED Requirements

### Requirement: La autonomía se puede elegir al continuar

Al dirigir una conversación en pausa, el cliente SHALL poder nombrar la autonomía del
tramo nuevo, incluida la ausencia de modo. WHERE no la nombra, SHALL regir la que la
conversación tenía. La autonomía nombrada SHALL regir desde la primera petición del
tramo, y el registro SHALL contener el modo anterior, el nuevo y el cliente que lo
pidió. WHERE la conversación resulta estar viva y el modo nombrado difiere del
vigente, la dirección MUST rehusarse sin encolar nada y SHALL decir el modo vigente:
ahí la autonomía se cambia con su verbo. Los flujos de postura fija NO SHALL aceptarlo.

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

## MODIFIED Requirements

### Requirement: Una regla decidida rige desde ya

Una regla creada al decidir una petición SHALL regir de inmediato en las sesiones
vivas a las que alcanza, y las peticiones en espera que casan con ella SHALL
resolverse con procedencia de regla. Una regla de sesión SHALL vivir solo en la
memoria del daemon: SHALL seguir vigente en los tramos siguientes de su conversación
mientras el daemon siga vivo, y SHALL terminar con el daemon o al retirarla. El daemon
NO SHALL reconstruir una regla de sesión desde el registro ni desde ningún archivo, y
NO SHALL aplicarla a otra conversación. El daemon NO SHALL incorporar a una sesión viva
cambios del archivo de reglas que no pasaron por una decisión. Los flujos de postura
fija NO SHALL recibir reglas vivas.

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

#### Scenario: Un archivo de reglas editado a mitad de sesión no concede
- **WHEN** el archivo de reglas del proyecto cambia sin una decisión
- **THEN** las sesiones vivas SHALL seguir con las reglas que tenían
