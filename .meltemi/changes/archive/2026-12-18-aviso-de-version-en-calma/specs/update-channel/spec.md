# update-channel — delta

## MODIFIED Requirements

### Requirement: El cliente sabe qué hay de nuevo en lo que tiene instalado

El cliente SHALL poder consultar, para cada pieza de Meltemi instalada en la
máquina —el núcleo, el escritorio y el CLI de Diagrams—, si su última release es
más nueva que la instalada, y SHALL decirlo en una sola lista con la versión
instalada y la nueva de cada una. El escritorio SHALL consultarlo al abrir y
también mientras sigue abierto, como mucho una vez al día. Esa consulta automática SHALL poder apagarse desde Ajustes
y desde la configuración, y apagada NO SHALL hacerse; la consulta que el usuario
pide SHALL hacerse siempre. Sin respuesta, el cliente SHALL decir que no pudo
consultar, sin bloquear nada más.

#### Scenario: Una versión nueva se nombra con las dos versiones

- **WHEN** la última release de una pieza instalada es más nueva que la instalada
- **THEN** el cliente SHALL nombrar esa pieza con su versión instalada y la nueva

#### Scenario: Al día no hay aviso

- **WHEN** ninguna pieza instalada tiene una release más nueva
- **THEN** el escritorio NO SHALL mostrar aviso alguno

#### Scenario: Una consulta reciente no se repite

- **WHEN** el escritorio abre y la última consulta automática tiene menos de un día
- **THEN** NO SHALL hacer ninguna petición de red
- **AND** SHALL comparar las versiones guardadas con lo instalado ahora

#### Scenario: Una aplicación abierta varios días se entera

- **WHILE** el escritorio sigue abierto
- **WHEN** pasa más de un día desde la última consulta automática
- **THEN** SHALL consultar sin que nadie lo pida

#### Scenario: Apagada no se consulta sola

- **WHILE** la consulta automática está apagada en Ajustes o en la configuración
- **WHEN** el escritorio abre o sigue abierto
- **THEN** NO SHALL hacer ninguna petición de red para buscar versiones

#### Scenario: Sin red se dice y se sigue

- **IF** la consulta no obtiene respuesta
- **THEN** el cliente SHALL decir que no pudo consultar
- **AND** todo lo demás SHALL seguir funcionando

#### Scenario: Una compilación desde el código no avisa

- **WHEN** el cliente corre desde un árbol de compilación
- **THEN** SHALL nombrarlo como compilado desde el código
- **AND** NO SHALL ofrecer actualizarlo
