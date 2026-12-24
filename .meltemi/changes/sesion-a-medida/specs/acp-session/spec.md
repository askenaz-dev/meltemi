# acp-session — delta

## ADDED Requirements

### Requirement: La sesión hereda de su configuración y lo que elige queda escrito

Lo que una sesión lleva además de su agente y su autonomía —los servidores MCP que
recibe, si entran los propios del agente, las skills añadidas, el modelo y el
esfuerzo— SHALL resolverse, por cada valor, de lo que la persona eligió para la
conversación, después de lo que su configuración declara por defecto y, sin ninguno
de los dos, del comportamiento sin elección. El registro SHALL decir, al abrir cada
tramo, con qué arrancó y de dónde salió cada valor, y SHALL decir cada cambio que la
persona haga después. NO SHALL contener valores de variables de entorno.

El contrato SHALL permitir leer con qué corre una sesión —cada pieza con su origen y
su estado— desde el escritorio, la TUI y la CLI.

#### Scenario: Lo elegido para la sesión pisa lo que declara la configuración

- **WHERE** la configuración declara un modelo por defecto y no entrega un servidor
- **WHEN** la sesión arranca eligiendo otro modelo y ese servidor
- **THEN** SHALL regir lo elegido por la sesión

#### Scenario: El registro dice con qué arrancó cada tramo

- **WHEN** arranca un tramo
- **THEN** su registro SHALL nombrar los servidores y las skills con que arrancó
- **AND** SHALL decir si cada valor vino de la persona, de la configuración o de
  ninguna de las dos

#### Scenario: Lo que la sesión lleva no incluye valores de entorno

- **WHEN** se lee con qué corre una sesión
- **THEN** la respuesta SHALL traer nombres, orígenes y estados
- **AND** NO SHALL traer el valor de variable alguna

### Requirement: Cada cambio dice cuándo rige

Cambiar lo que lleva una sesión SHALL responder, por cada valor, cuándo rige: ya, en
el siguiente turno o en el tramo siguiente. Un cambio que exige relanzar al agente NO
SHALL interrumpir el turno en curso ni reiniciar el proceso por su cuenta: SHALL
quedar guardado para la conversación. El agente, la configuración y el perfil de
Forge de una conversación NO SHALL poder cambiarse; el intento SHALL rehusarse
diciendo qué hacer.

#### Scenario: Cambiar los servidores no toca el proceso en marcha

- **WHILE** una sesión está viva
- **WHEN** la persona cambia sus servidores MCP
- **THEN** la respuesta SHALL decir que rige en el tramo siguiente
- **AND** el proceso del agente SHALL seguir como estaba

#### Scenario: La autonomía dice que rige ya

- **WHEN** la persona cambia la autonomía de una sesión viva
- **THEN** la respuesta SHALL decir que rige desde la siguiente petición

#### Scenario: El perfil de Forge no se cambia en la conversación

- **WHEN** un cliente pide cambiar el perfil de Forge de una conversación abierta
- **THEN** el daemon SHALL rehusar diciendo que se fija al crearla

### Requirement: Un tramo que continúa arranca con lo elegido para la conversación

Un tramo que continúa una conversación SHALL arrancar con lo que la conversación
tiene elegido en ese momento, incluido lo cambiado durante la pausa o con la sesión
viva. WHERE la conversación no eligió un valor, SHALL regir lo que ya rige al
continuar. WHERE el agente toma el modelo o el esfuerzo al lanzarse, el valor elegido
SHALL viajar en el lanzamiento del tramo, y su evento de inicio SHALL decirlo.

#### Scenario: Lo cambiado en la pausa rige en el tramo nuevo

- **WHERE** la persona cambió los servidores de una conversación en pausa
- **WHEN** la conversación se retoma
- **THEN** el tramo nuevo SHALL arrancar con los servidores cambiados

#### Scenario: El modelo elegido en la pausa viaja al retomar

- **WHERE** el agente toma el modelo al lanzarse
- **WHEN** la persona elige otro modelo en la pausa y retoma
- **THEN** el tramo nuevo SHALL lanzarse con ese modelo y SHALL decirlo

#### Scenario: Sin elección el tramo conserva lo que tenía

- **WHERE** la conversación no cambió nada desde su tramo anterior
- **WHEN** se retoma
- **THEN** el tramo nuevo SHALL arrancar con los mismos servidores y skills
