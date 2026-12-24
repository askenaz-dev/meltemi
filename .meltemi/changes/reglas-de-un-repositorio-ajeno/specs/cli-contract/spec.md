# cli-contract — delta

## ADDED Requirements

### Requirement: Verbos para las reglas que trae un proyecto

La gramática SHALL ofrecer `projects rules [raíz]`,
`projects accept <raíz> <huella> [<n>…]` y `projects withdraw <raíz> <n>…`,
mapeados a `permission/project-rules` y `permission/accept-rules`.
`projects rules` SHALL numerar las reglas del archivo del proyecto, decir de cada
una si espera, está aceptada o rige siempre, marcar la que no nombra comando ni
ruta, y terminar con la huella de las que esperan. `projects accept` SHALL aceptar
las numeradas, o todas las que esperan si no se numera ninguna, y SHALL exigir la
huella. WHERE la huella no corresponde a lo que el archivo trae, el binario SHALL
rehusar con el código de operación rechazada por política (`12`), NO SHALL aceptar
nada y SHALL decir que hay que listarlas otra vez. `rules <sesión>` SHALL decir
cuántas reglas del proyecto esperan. Todos SHALL aceptar `--json`.

#### Scenario: projects rules dice el estado de cada regla
- **WHEN** se invoca `projects rules` en un proyecto con reglas que esperan
- **THEN** la salida SHALL numerarlas, decir el estado de cada una y dar la huella

#### Scenario: accept con una huella vieja no acepta
- **WHEN** el archivo de reglas cambia y se invoca `projects accept` con la huella anterior
- **THEN** el binario SHALL terminar con `12`
- **AND** ninguna regla SHALL quedar aceptada

#### Scenario: accept hace regir la regla
- **WHEN** se invoca `projects accept <raíz> <huella> 1` con la huella vigente
- **THEN** la regla 1 SHALL regir en las sesiones del proyecto
- **AND** las demás SHALL seguir esperando
