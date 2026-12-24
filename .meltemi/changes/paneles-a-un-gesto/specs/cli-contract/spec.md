# cli-contract — delta

## ADDED Requirements

### Requirement: Verbo para los cambios de una sesión

La gramática SHALL ofrecer `changes <sesión>`, mapeado a la lectura de cambios
de la sesión. Sin más argumentos SHALL imprimir una línea por archivo con su
clase y sus cuentas. `--diff` SHALL imprimir el diff de todos los archivos o,
con una ruta, el de ese archivo. `--json` SHALL imprimir la respuesta del
contrato. WHERE no hay punto de restauración, SHALL decirlo en la salida de
error y listar lo que el agente tocó.

#### Scenario: changes lista los archivos

- **WHEN** se invoca `changes <sesión>` sobre una sesión que modificó dos archivos
- **THEN** la salida SHALL tener dos líneas, cada una con su clase y sus cuentas

#### Scenario: changes --diff con ruta

- **WHEN** se invoca `changes <sesión> --diff src/a.rs`
- **THEN** la salida SHALL ser el diff de ese archivo

#### Scenario: changes --json es el contrato

- **WHEN** se invoca `changes <sesión> --json`
- **THEN** la salida SHALL validar contra el schema de la respuesta
