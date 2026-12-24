# agent-harness — delta

## ADDED Requirements

### Requirement: Cinco ámbitos de harness con precedencia declarada

El harness SHALL componerse de cinco ámbitos, del más general al más específico:
global del usuario, global por agente, global por configuración, del proyecto, y del
proyecto por agente. Lo específico SHALL pisar a lo general y el proyecto SHALL
pisar al usuario.

El eje por agente SHALL ser un directorio nombrado con el identificador del catálogo
de flota. El eje por configuración SHALL ser un directorio de la raíz del usuario
nombrado con el identificador de una configuración del usuario. Un identificador que
el catálogo no conozca SHALL listarse como desconocido y NO SHALL proyectarse:
proyectar a un destinatario que el núcleo no sabe nombrar es escribir a ciegas.

NO SHALL existir un ámbito de proyecto por configuración: un repositorio no nombra
la cuenta de una persona.

#### Scenario: Lo específico pisa lo general

- **WHERE** una misma regla existe en el ámbito global y en el del proyecto
- **THEN** SHALL regir la del proyecto
- **AND** la global SHALL seguir siendo visible como pisada

#### Scenario: Un agente que el catálogo no conoce no recibe proyección

- **WHERE** existe un directorio por agente cuyo identificador no está en el
  catálogo de flota
- **THEN** SHALL listarse como desconocido con su ruta
- **AND** NO SHALL proyectarse su contenido a destino alguno

#### Scenario: La regla de una configuración pisa a la de su agente

- **WHERE** una misma regla existe en el ámbito global por agente y en el de una
  configuración de ese agente
- **WHEN** se consulta el harness de esa configuración
- **THEN** SHALL regir la de la configuración
- **AND** la del agente SHALL verse como pisada

#### Scenario: El proyecto pisa a la regla de una configuración

- **WHERE** una misma regla existe en el ámbito de una configuración y en el del
  proyecto
- **THEN** SHALL regir la del proyecto

#### Scenario: Una configuración desconocida no recibe proyección

- **WHERE** existe un directorio por configuración cuyo identificador no es una
  configuración del usuario
- **THEN** SHALL listarse como desconocido con su ruta
- **AND** NO SHALL proyectarse su contenido a destino alguno

#### Scenario: Un directorio de configuración dentro de un proyecto no es un ámbito

- **WHERE** un repositorio trae un directorio por configuración en su harness
- **THEN** su contenido NO SHALL regir ni proyectarse
- **AND** la vista SHALL decir por qué

### Requirement: Las reglas se resuelven para su destinatario

La resolución por nombre SHALL considerar únicamente los ámbitos que tocan al agente
y a la configuración consultados. Una regla de otro agente o de otra configuración
NO SHALL pisar ni ocultar una del destinatario.

#### Scenario: Dos agentes con una regla del mismo nombre conservan cada uno la suya

- **WHERE** dos agentes tienen, cada uno en su ámbito global por agente, una regla
  con el mismo nombre
- **WHEN** se consulta el harness de uno de ellos
- **THEN** SHALL regir la suya
- **AND** la del otro agente NO SHALL aparecer

#### Scenario: Dos configuraciones del mismo agente no se pisan

- **WHERE** dos configuraciones de un agente tienen una regla con el mismo nombre
- **WHEN** se entregan las reglas de cada una
- **THEN** cada destino SHALL recibir la regla de su configuración

### Requirement: La vista efectiva se acota a una configuración

El daemon SHALL poder responder qué harness aplica a una configuración, con el
ámbito de origen de cada pieza —incluido el de la configuración— y con el estado del
destino donde esas reglas se entregan: escritas, a la espera de consentimiento,
ignoradas por el agente o sin destino verificado.

#### Scenario: La vista de una configuración nombra el ámbito de cada regla

- **WHEN** se consulta el harness efectivo de una configuración
- **THEN** cada pieza SHALL declarar su ámbito de origen y su ruta
- **AND** las reglas propias de la configuración SHALL distinguirse de las de su
  agente

#### Scenario: La vista dice si las reglas llegaron a su destino

- **WHERE** el destino de una configuración no tiene consentimiento
- **WHEN** se consulta su harness efectivo
- **THEN** la respuesta SHALL decir que las reglas no se han escrito y por qué
- **AND** SHALL nombrar el archivo

## REMOVED Requirements

### Requirement: Cuatro ámbitos de harness con precedencia declarada

**Reason**: el harness gana un quinto ámbito, usuario × configuración, y el título
cuenta cuatro.
**Migration**: lo sustituye «Cinco ámbitos de harness con precedencia declarada»,
que conserva sus dos escenarios con el mismo nombre y el mismo orden entre los
ámbitos que ya existían.
