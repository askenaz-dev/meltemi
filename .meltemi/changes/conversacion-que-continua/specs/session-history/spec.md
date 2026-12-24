# session-history — delta

## ADDED Requirements

### Requirement: Listado, lectura y seguimiento por conversación

El daemon SHALL exponer `conversation/list`, con una entrada por conversación y los
filtros de proyecto, estado y límite del listado de sesiones. Cada entrada SHALL
llevar su id, su proyecto, su título, su agente y su configuración, su estado, el id
de su último tramo y cuántos tramos tiene, su inicio y su última actividad, su
autonomía, su modelo y su esfuerzo. WHERE está en pausa, SHALL llevar el motivo, el
instante, si fue un fallo y su causa, qué hará una instrucción —retomar, reintentar,
continuar con el registro o nada— y cuántas instrucciones no salieron.

El daemon SHALL exponer `conversation/log`, con lectura paginada del hilo entero: las
líneas de los registros de sus tramos, tal cual y en orden, y dónde empieza cada
tramo. NO SHALL añadir líneas que no estén en esos registros.

El daemon SHALL exponer `conversation/watch`, que entrega a la conexión los eventos del
tramo vivo de una conversación y los de los tramos que se abran después, sin que el
cliente vuelva a pedirlo.

Los tres verbos SHALL aceptar el id de cualquier tramo. `session/list`, `session/log`
y `session/watch` SHALL seguir respondiendo por sesión, como hasta ahora.

#### Scenario: Una conversación de tres tramos es una entrada
- **WHEN** un cliente invoca `conversation/list` sobre un proyecto con una conversación de tres tramos
- **THEN** la respuesta SHALL llevar una sola entrada para ella, con sus tres tramos contados
- **AND** su última actividad SHALL ser la del tercer tramo

#### Scenario: La entrada en pausa dice qué hará escribir
- **WHEN** un cliente lista una conversación en pausa cuyo agente no anuncia carga
- **THEN** su entrada SHALL decir que una instrucción continuará con el registro
- **AND** SHALL llevar el motivo y el instante de la pausa

#### Scenario: El hilo se lee de principio a fin con sus tramos
- **WHEN** un cliente pide por páginas `conversation/log` de una conversación de dos tramos
- **THEN** SHALL recibir las líneas del primero y después las del segundo, sin cambios
- **AND** la respuesta SHALL decir en qué línea empieza cada tramo

#### Scenario: Seguir una conversación alcanza al tramo que venga
- **WHILE** una conexión sigue una conversación en pausa
- **WHEN** otro cliente la continúa
- **THEN** la conexión SHALL recibir los eventos del tramo nuevo sin pedir nada más

#### Scenario: El listado por sesión no cambia
- **WHEN** un cliente invoca `session/list` sobre el mismo proyecto
- **THEN** SHALL recibir una entrada por tramo, cada una con su `conversationId`

## MODIFIED Requirements

### Requirement: Reanudación negociada con degradación honesta

El daemon SHALL ofrecer reanudar una sesión únicamente cuando el agente anunció
la capacidad de carga de sesiones en su handshake, abriendo una sesión nueva que
solicita la carga de la anterior y que es un tramo más de la misma conversación; sin
la capacidad, las superficies MUST decir que el agente no reanuda y SHALL ofrecer
continuar con el registro, con palabras distintas de las de reanudar: NO SHALL
presentar esa continuación como memoria del agente. La acción de reanudar MUST
advertir que el estado del repositorio pudo cambiar.

#### Scenario: Reanudar con capacidad anunciada
- **WHEN** el usuario reanuda una sesión de un agente que anuncia carga de sesiones
- **THEN** el daemon SHALL abrir una sesión nueva solicitando la carga de la anterior
- **AND** la nueva sesión SHALL quedar vinculada a la original en sus metadatos
- **AND** ambas SHALL declarar la misma conversación

#### Scenario: Sin capacidad, honestidad
- **WHERE** el agente no anuncia carga de sesiones
- **THEN** la superficie SHALL decir que el agente no reanuda y SHALL ofrecer continuar con el registro
- **AND** SHALL NOT ofrecer una reanudación que no puede cumplir

#### Scenario: Continuar con el registro no se llama reanudar
- **WHEN** una conversación continúa con un informe de traspaso
- **THEN** sus metadatos SHALL decir que continuó con informe
- **AND** ninguna superficie SHALL mostrarla como retomada
