# cli-contract — delta

## ADDED Requirements

### Requirement: Verbos para las reglas y la autonomía de una sesión

La gramática SHALL ofrecer `autonomy <sesión> manual|semi|autonomous|rules`,
`rules <sesión>` y `forget <sesión> <regla>`, mapeados a `session/set-autonomy`,
`permission/rules` y `permission/forget`. `approve` SHALL aceptar
`--remember session|project`, y SHALL crear solo una regla que el daemon propuso
para esa petición. WHERE no hay propuesta, SHALL rehusar con la razón y NO SHALL
decidir nada. La salida SHALL nombrar la regla creada y, si se guardó, su archivo.

#### Scenario: approve recuerda durante la sesión
- **WHEN** se invoca `approve <petición> --remember session`
- **THEN** la petición SHALL concederse y la regla de sesión propuesta SHALL regir

#### Scenario: Recordar sin propuesta no decide
- **WHEN** se invoca `approve <petición> --remember project` y el daemon no propone regla
- **THEN** el binario SHALL rehusar con la razón
- **AND** la petición SHALL seguir esperando

#### Scenario: autonomy cambia una sesión viva
- **WHEN** se invoca `autonomy <sesión> semi`
- **THEN** la sesión SHALL seguir viva en modo semi
