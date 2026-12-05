# cli-contract — delta

## ADDED Requirements

### Requirement: La CLI consulta y aplica las actualizaciones

`meltemi update --check` SHALL decir qué piezas instaladas tienen versión nueva, con su
versión instalada y la nueva, y SHALL terminar con un código distinto de cero cuando
haya alguna. `meltemi update` SHALL aplicar las que se aplican desde Meltemi, pidiendo
confirmación salvo con `--yes`, y SHALL mostrar el comando de las que actualiza un
gestor. Las dos órdenes SHALL aceptar `--json`.

#### Scenario: Consultar sin cambiar nada

- **WHEN** el usuario corre `meltemi update --check`
- **THEN** la CLI SHALL listar lo que tiene versión nueva
- **AND** NO SHALL descargar ni cambiar nada

#### Scenario: Sin confirmación no se aplica

- **WHEN** el usuario corre `meltemi update` sin `--yes` y no confirma
- **THEN** la CLI NO SHALL aplicar ninguna actualización
