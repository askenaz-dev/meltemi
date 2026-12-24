# cli-contract — delta

## ADDED Requirements

### Requirement: La CLI dice si las herramientas internas pasan

`rules <sesión>` SHALL decir, además de la autonomía y las reglas, si las
herramientas internas del agente pasan sin preguntar en esa sesión o preguntan, y
en el segundo caso por qué: el modo manual o la configuración. `permissions` SHALL
marcar la petición que el daemon declara interna. Con `--json` las dos salidas
SHALL llevar ese hecho como campo.

#### Scenario: rules dice que las internas pasan
- **WHEN** se invoca `rules <sesión>` sobre una sesión sin modo
- **THEN** la salida SHALL decir que las herramientas internas del agente pasan sin preguntar

#### Scenario: rules dice por qué preguntan
- **WHEN** se invoca `rules <sesión>` sobre una sesión en modo manual
- **THEN** la salida SHALL decir que las herramientas internas preguntan y que es por el modo

#### Scenario: permissions marca la herramienta interna
- **WHEN** se invoca `permissions --json` con una herramienta interna esperando
- **THEN** su entrada SHALL decir que es interna
