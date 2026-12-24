# cli-contract — delta

## ADDED Requirements

### Requirement: Verbo para reubicar un proyecto

La gramática SHALL ofrecer `projects relocate <ruta-vieja> <ruta-nueva>`,
mapeado a la reubicación de un proyecto del registro. La salida SHALL decir la
raíz nueva y cuántas conversaciones conserva. Un rehúso SHALL decir la razón y
salir con un código propio.

#### Scenario: relocate dice lo que conserva

- **WHEN** se invoca `projects relocate` sobre un proyecto con tres conversaciones
- **THEN** la salida SHALL decir la raíz nueva y que conserva tres conversaciones

#### Scenario: relocate rehúsa una carpeta que no existe

- **WHEN** se invoca `projects relocate` hacia una carpeta que no existe
- **THEN** el binario SHALL rehusar con la razón
- **AND** el registro SHALL quedar como estaba
