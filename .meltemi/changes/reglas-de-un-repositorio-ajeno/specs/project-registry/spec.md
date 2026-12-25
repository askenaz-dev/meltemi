# project-registry — delta

## ADDED Requirements

### Requirement: El listado dice cuántas reglas del proyecto esperan

`project/list` SHALL decir, de cada proyecto cuya raíz existe, cuántas reglas de su
archivo de reglas esperan aceptación en este equipo y cuántas de ellas la persona
todavía no vio, de modo que ningún cliente necesite leer el repositorio para
saberlo. Un proyecto sin archivo de reglas SHALL responder cero.

#### Scenario: Un proyecto clonado con reglas lo dice en el listado
- **WHEN** un cliente invoca `project/list` y un proyecto registrado trae tres reglas `allow` que nadie aceptó
- **THEN** su entrada SHALL decir que tres reglas esperan y que las tres son nuevas

#### Scenario: Lo visto y dejado sigue esperando pero no es nuevo
- **WHEN** la persona deja sin aceptar esas reglas y se vuelve a listar
- **THEN** la entrada SHALL decir que tres esperan y que ninguna es nueva
