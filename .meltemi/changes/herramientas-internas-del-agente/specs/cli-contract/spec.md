# cli-contract — delta

## ADDED Requirements

### Requirement: La CLI dice si las herramientas internas pasan

`rules <sesión>` SHALL decir, además de la autonomía y las reglas, si las
herramientas internas del agente pasan sin preguntar en esa sesión o preguntan, y
en el segundo caso por qué: el modo manual, la configuración, o que al agente no lo
pilota un adaptador propio de Meltemi. SHALL decirlo también de un flujo de postura
fija, y SHALL decir que se deniegan cuando lo que rige la sesión deniega toda
herramienta sin clase. `permissions` SHALL marcar la petición que el daemon declara
interna. Con `--json` las dos salidas SHALL llevar ese hecho como campo. WHERE el
daemon dé una razón que esta versión de la CLI no conoce, `rules` NO SHALL decir
nada de las herramientas internas y SHALL mostrar el resto.

#### Scenario: rules dice que las internas pasan
- **WHEN** se invoca `rules <sesión>` sobre una sesión sin modo
- **THEN** la salida SHALL decir que las herramientas internas del agente pasan sin preguntar

#### Scenario: rules dice por qué preguntan
- **WHEN** se invoca `rules <sesión>` sobre una sesión en modo manual
- **THEN** la salida SHALL decir que las herramientas internas preguntan y que es por el modo

#### Scenario: rules dice que un flujo que deniega todo las deniega
- **WHEN** se invoca `rules <sesión>` sobre una sesión cuyo flujo deniega toda herramienta sin clase
- **THEN** la salida SHALL decir que las herramientas internas del agente se deniegan

#### Scenario: Una razón que la CLI no conoce no rompe rules
- **WHEN** el daemon contesta a `rules <sesión>` con una razón que esta versión no conoce
- **THEN** la salida SHALL mostrar la autonomía y las reglas
- **AND** NO SHALL decir nada de las herramientas internas

#### Scenario: permissions marca la herramienta interna
- **WHEN** se invoca `permissions --json` con una herramienta interna esperando
- **THEN** su entrada SHALL decir que es interna
