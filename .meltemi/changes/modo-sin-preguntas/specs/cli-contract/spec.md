# cli-contract — delta

## MODIFIED Requirements

### Requirement: Taxonomía de códigos de salida
El binario SHALL usar una taxonomía de códigos de salida estable: `0` éxito, `1`
error interno inesperado, `2` error de uso, `10` daemon inalcanzable, `11` error
de contrato, `12` operación rechazada por política, `13` operación cancelada,
`14` validación con hallazgos, `15` turno del agente terminado sin decir ni
hacer nada, `17` confirmación que nadie pudo dar. Todo subcomando MUST terminar
con el código que corresponde a su desenlace.

#### Scenario: Éxito termina en cero
- **WHEN** un subcomando operativo completa su cometido sin error
- **THEN** el binario SHALL terminar con el código `0`

#### Scenario: Daemon inalcanzable
- **WHEN** un subcomando respaldado por RPC no logra conectar ni arrancar el daemon
- **THEN** el binario SHALL terminar con el código `10`

#### Scenario: Respuesta de error del contrato
- **WHERE** el daemon responde con un error JSON-RPC o rechaza la versión de protocolo
- **THEN** el binario SHALL terminar con el código `11`

#### Scenario: Validación con hallazgos distinguible
- **WHEN** una validación concluye con diagnósticos
- **THEN** el binario SHALL terminar con el código `14`
- **AND** una validación limpia SHALL terminar con el código `0`

#### Scenario: Turno vacío distinguible
- **WHEN** un subcomando recibe una respuesta que declara vacío el turno que informa
- **THEN** el binario SHALL terminar con el código `15`
- **AND** el mismo subcomando con un turno que llevó trabajo SHALL terminar con el código `0`

#### Scenario: Una confirmación que nadie pudo dar es distinguible
- **WHEN** un subcomando necesita una confirmación, no hay terminal donde pedirla y nadie la escribió en la orden
- **THEN** el binario SHALL terminar con el código `17` sin pedir nada al daemon
- **AND** una confirmación que la persona negó en el terminal SHALL terminar con el código `13`

### Requirement: Verbos para las reglas y la autonomía de una sesión

La gramática SHALL ofrecer `autonomy <sesión> manual|semi|autonomous|full|rules`,
`rules <sesión>` y `forget <sesión> <regla>`, mapeados a `session/set-autonomy`,
`permission/rules` y `permission/forget`. `approve` SHALL aceptar
`--remember session|project`, y SHALL crear solo una regla que el daemon propuso
para esa petición. WHERE no hay propuesta, SHALL rehusar con la razón y NO SHALL
decidir nada. La salida SHALL nombrar la regla creada y, si se guardó, su archivo.

`autonomy <sesión> full` SHALL aceptar `--until turn|session`, con el turno por
defecto. WHERE hay terminal, SHALL imprimir la advertencia y pedir una respuesta
cuya opción por defecto es no: solo una `y` es un sí. WHERE no la hay, SHALL
exigir `--yes` y, sin él, SHALL rehusar con el código de salida `17`, sin pedir
nada al daemon y sin cambiar el modo. El terminal es la entrada y la salida de
errores estándar: la salida estándar queda para el resultado. Los verbos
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
