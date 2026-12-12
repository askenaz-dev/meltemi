# agent-harness — delta

## ADDED Requirements

### Requirement: Cada pilar del harness tiene un solo dueño

El harness del IDE SHALL entregar al agente únicamente reglas, en sus cuatro
ámbitos. Las skills, los hooks y los agentes especialistas SHALL llegar al
agente solo como parte de un perfil de Meltemi Forge aplicado a la sesión.

El IDE NO SHALL proyectar skills, hooks ni agentes especialistas por un camino
propio.

Las reglas del harness del IDE y las reglas de un perfil SHALL sumarse: ninguna
de las dos fuentes SHALL reescribir ni quitar lo que la otra entrega.

La vista efectiva del harness SHALL mostrar, para una sesión con perfil, las
piezas que el perfil aporta junto a las reglas del IDE, y SHALL decir de cuál de
las dos fuentes viene cada pieza.

#### Scenario: Una skill llega solo por un perfil

- **WHEN** una sesión arranca sin perfil de Forge
- **THEN** el IDE NO SHALL entregar al agente ninguna skill, hook ni agente
  especialista
- **AND** las reglas del harness del IDE SHALL entregarse como siempre

#### Scenario: Las reglas de las dos fuentes se suman

- **WHEN** una sesión arranca con un perfil de Forge que trae reglas
- **AND** el proyecto tiene reglas en el harness del IDE
- **THEN** el agente SHALL recibir las dos
- **AND** ninguna SHALL haber sido reescrita por la otra fuente

#### Scenario: La vista efectiva dice de dónde vino cada pieza

- **WHEN** se consulta el harness efectivo de una sesión con perfil
- **THEN** cada pieza SHALL aparecer con su fuente: el harness del IDE, con su
  ámbito, o el perfil, con su nombre, su versión y su huella
