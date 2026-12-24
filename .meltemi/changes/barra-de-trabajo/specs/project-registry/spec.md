# project-registry — delta

## ADDED Requirements

### Requirement: Un proyecto cambia de carpeta sin perder su historial

El daemon SHALL ofrecer reubicar un proyecto del registro a otra carpeta. Tras
reubicarlo, el listado de proyectos SHALL mostrarlo con su raíz nueva y sus
conversaciones SHALL seguir listándose bajo él. La carpeta nueva SHALL existir;
WHERE no existe, o ya es la raíz de otro proyecto del registro, el daemon SHALL
rehusar sin cambiar nada. Los registros de las sesiones NO SHALL reescribirse.
El método SHALL ser invocable desde la CLI, desde la paleta de la TUI y desde el
registro tipado de la GUI por igual (constitución §4).

#### Scenario: Reubicar conserva las conversaciones

- **WHERE** un proyecto con tres conversaciones tiene su carpeta ausente
- **WHEN** la persona lo reubica a una carpeta que existe
- **THEN** el listado SHALL mostrarlo con la raíz nueva y sin la marca de ausente
- **AND** sus tres conversaciones SHALL listarse bajo él

#### Scenario: Una carpeta que no existe se rehúsa

- **WHEN** se pide reubicar un proyecto a una carpeta que no existe
- **THEN** el daemon SHALL rehusar
- **AND** el proyecto SHALL conservar su raíz

#### Scenario: La carpeta de otro proyecto se rehúsa

- **WHEN** se pide reubicar un proyecto a la raíz de otro proyecto registrado
- **THEN** el daemon SHALL rehusar nombrando ese proyecto

#### Scenario: Los registros no se reescriben

- **WHEN** un proyecto se reubica
- **THEN** los archivos de registro de sus sesiones SHALL quedar byte a byte como estaban
