# cli-contract — delta

## ADDED Requirements

### Requirement: La CLI consulta y aplica las actualizaciones

`meltemi update --check` SHALL decir qué piezas instaladas tienen versión nueva,
con su versión instalada y la nueva, sin descargar nada, y SHALL terminar con el
código **16** cuando haya alguna y con 0 cuando no. `meltemi update` SHALL
aplicar las que se aplican desde Meltemi, pidiendo confirmación en la terminal
salvo con `--yes`, y SHALL mostrar el comando de las que actualiza un gestor. Sin
confirmación, la orden NO SHALL aplicar nada y SHALL terminar con 13. Las dos
formas SHALL aceptar `--json`. El código 16 SHALL formar parte de la taxonomía
estable de códigos de salida.

#### Scenario: Consultar sin cambiar nada

- **WHEN** el usuario corre `meltemi update --check`
- **THEN** la CLI SHALL listar lo que tiene versión nueva
- **AND** NO SHALL descargar ni cambiar nada

#### Scenario: Hay versiones nuevas sale con 16

- **WHEN** `meltemi update --check` encuentra una pieza con versión nueva
- **THEN** la CLI SHALL terminar con el código 16

#### Scenario: Sin confirmación no se aplica

- **WHEN** el usuario corre `meltemi update` sin `--yes` y no confirma
- **THEN** la CLI NO SHALL aplicar ninguna actualización
- **AND** SHALL terminar con el código 13

#### Scenario: `--yes` no termina sesiones

- **WHILE** hay sesiones vivas en el daemon local
- **WHEN** el usuario corre `meltemi update --yes` y el núcleo tiene versión nueva
- **THEN** la CLI NO SHALL detener el daemon
- **AND** SHALL nombrar las sesiones y terminar con el código 13
