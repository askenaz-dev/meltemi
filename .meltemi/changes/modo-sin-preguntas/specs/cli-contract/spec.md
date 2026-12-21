# cli-contract — delta

## MODIFIED Requirements

### Requirement: Verbos para las reglas y la autonomía de una sesión

La gramática SHALL ofrecer `autonomy <sesión> manual|semi|autonomous|full|rules`,
`rules <sesión>` y `forget <sesión> <regla>`, mapeados a `session/set-autonomy`,
`permission/rules` y `permission/forget`. `approve` SHALL aceptar
`--remember session|project`, y SHALL crear solo una regla que el daemon propuso
para esa petición. WHERE no hay propuesta, SHALL rehusar con la razón y NO SHALL
decidir nada. La salida SHALL nombrar la regla creada y, si se guardó, su archivo.

`autonomy <sesión> full` SHALL aceptar `--until turn|session`, con el turno por
defecto. WHERE hay terminal, SHALL imprimir la advertencia y pedir una respuesta
cuya opción por defecto es no. WHERE no la hay, SHALL exigir `--yes` y, sin él,
SHALL rehusar con un código de salida propio y sin cambiar el modo. Los verbos
que arrancan una sesión SHALL aplicar la misma regla a ese modo. La salida SHALL
decir el alcance.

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

#### Scenario: full sin terminal exige --yes
- **WHEN** se invoca `autonomy <sesión> full` sin terminal y sin `--yes`
- **THEN** el binario SHALL rehusar nombrando `--yes`
- **AND** la sesión SHALL conservar su modo

#### Scenario: full con terminal pregunta y no es el valor por defecto
- **WHEN** se invoca `autonomy <sesión> full` con terminal y la persona pulsa Enter
- **THEN** la sesión SHALL conservar su modo

#### Scenario: full dice su alcance
- **WHEN** se invoca `autonomy <sesión> full --until session --yes`
- **THEN** la salida SHALL decir que rige toda la sesión
