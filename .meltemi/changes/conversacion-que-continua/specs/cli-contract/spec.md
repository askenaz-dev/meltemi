# cli-contract — delta

## ADDED Requirements

### Requirement: Verbos para listar, leer y continuar una conversación

La gramática SHALL ofrecer `conversations [raíz]`, mapeado a `conversation/list`, y
`continue <conversación> [instrucción]`, mapeado a `conversation/list` y a
`session/direct`. `log` y `watch` SHALL aceptar `--thread`, mapeados a
`conversation/log` y `conversation/watch`. Todos SHALL aceptar el id de cualquier
tramo, y ninguno SHALL exigir la raíz del proyecto.

`continue` sin instrucción SHALL decir qué haría una instrucción —retomar, reintentar o
continuar con un informe— y por qué, sin cambiar nada. Con instrucción SHALL continuar
la conversación, esperar al turno e imprimir su desenlace, y su primera línea SHALL
decir cuál de las tres cosas ocurrió. `--report` SHALL imprimir el informe de traspaso
(`conversation/handoff-report`) sin enviar nada; `--report-file <ruta>` SHALL enviar
ese texto como informe;
`--no-report` SHALL continuar sin él. `--mode` SHALL nombrar la autonomía del tramo
nuevo con los mismos valores que al arrancar. `--last` SHALL nombrar la conversación
más reciente del proyecto en lugar de un id.

`direct` sobre una conversación en pausa SHALL hacer lo mismo que `continue` con
instrucción. `sessions` SHALL seguir listando por sesión, cada una con su
`conversationId`. Una conversación que el daemon no conoce SHALL terminar con el
código de error de contrato. La salida con `--json` SHALL ser un objeto que lleve la
continuación ocurrida.

#### Scenario: continue sin instrucción no cambia nada
- **WHEN** se invoca `continue <conversación>` sobre una conversación en pausa
- **THEN** el binario SHALL decir qué haría una instrucción y el motivo de la pausa
- **AND** NO SHALL abrirse ningún tramo

#### Scenario: continue retoma y dice que retomó
- **WHEN** se invoca `continue <conversación> <instrucción>` y el agente anuncia carga
- **THEN** la conversación SHALL retomarse con esa instrucción
- **AND** la primera línea de la salida SHALL decir que retomó

#### Scenario: continue con informe dice que no es una reanudación
- **WHEN** se invoca `continue <conversación> <instrucción>` y el agente no anuncia carga
- **THEN** la conversación SHALL continuar con el informe del daemon
- **AND** la salida SHALL decir que el agente empezó de nuevo con un informe

#### Scenario: El informe se imprime sin enviar
- **WHEN** se invoca `continue <conversación> --report`
- **THEN** el binario SHALL imprimir el informe de traspaso
- **AND** NO SHALL abrirse ningún tramo

#### Scenario: conversations lista una fila por conversación
- **WHEN** se invoca `conversations --json` en un proyecto con una conversación de tres tramos
- **THEN** el binario SHALL emitir exactamente un objeto JSON con una entrada para ella

#### Scenario: log con thread imprime el hilo entero
- **WHEN** se invoca `log <sesión> --thread` con el id de un tramo de una conversación de dos
- **THEN** el binario SHALL emitir los registros de ambos tramos, en orden y tal cual

#### Scenario: Una conversación desconocida es error de contrato
- **WHEN** se invoca `continue` con un id que el daemon no conoce
- **THEN** el binario SHALL terminar con el código `11`
