# mcp-passthrough — delta

## MODIFIED Requirements

### Requirement: Declaración única de servidores MCP
La configuración SHALL permitir declarar servidores MCP por proyecto y por
usuario (nombre y transporte stdio o HTTP), y todo valor sensible MUST declararse
por referencia a variable de entorno del usuario, nunca como literal exigido. La
configuración de proyecto SHALL complementar a la global. Un servidor declarado
por el proyecto SHALL incorporarse a las sesiones solo después de que la persona
lo acepte en este equipo; ante nombre repetido, el del proyecto MUST prevalecer
una vez aceptado, y hasta entonces SHALL regir el del usuario.

#### Scenario: Servidor declarado una vez
- **WHEN** el proyecto declara un servidor MCP stdio con su comando y la persona lo aceptó
- **THEN** el daemon SHALL incorporarlo al conjunto a inyectar en las sesiones del proyecto

#### Scenario: Nombre repetido resuelto por ámbito
- **WHERE** el usuario y el proyecto declaran un servidor con el mismo nombre y el del proyecto está aceptado
- **THEN** la declaración del proyecto SHALL prevalecer

#### Scenario: Nombre repetido sin aceptar deja el del usuario
- **WHERE** el usuario y el proyecto declaran un servidor con el mismo nombre y el del proyecto no está aceptado
- **WHEN** arranca una sesión del proyecto
- **THEN** la creación de sesión SHALL incluir el servidor del usuario
- **AND** NO SHALL incluir el del proyecto

### Requirement: Visibilidad y registro de la inyección
El registro JSONL de la sesión SHALL incluir el evento de inyección con los
nombres de los servidores entregados, y el detalle de Sesión SHALL mostrar qué
recibió el agente. El catálogo SHALL exponer el soporte MCP como atributo del
agente.

El registro SHALL decir además, por cada tramo, qué servidores se eligieron y de
dónde salió la elección —la persona, la configuración o lo declarado—, y lo que el
agente anunció haber conectado, con su estado al arrancar. Lo anunciado es texto del
agente: SHALL acotarse en cantidad y en largo antes de registrarse. El detalle de la
sesión SHALL mostrar por cada servidor su origen y su estado, y WHERE el agente no
anuncia nada SHALL decirlo en lugar de mostrar un estado.

#### Scenario: Inyección auditada por nombre
- **WHEN** una sesión arranca con servidores inyectados
- **THEN** el log SHALL registrar sus nombres
- **AND** SHALL NOT registrar credenciales ni valores de entorno

#### Scenario: El estado que anuncia el agente queda en el registro
- **WHEN** el agente anuncia que un servidor entregado no conectó
- **THEN** el registro de la sesión SHALL decir el nombre del servidor y ese estado
- **AND** el detalle de la sesión SHALL mostrarlo

#### Scenario: Un agente que no anuncia nada no recibe un estado inventado
- **WHERE** el agente no anuncia el estado de sus servidores
- **THEN** el detalle SHALL mostrar los servidores entregados
- **AND** SHALL decir que el agente no informa de su estado

#### Scenario: Un anuncio desmedido se acota
- **WHEN** el agente anuncia más nombres de los que la cota admite
- **THEN** el registro SHALL guardar los que caben y cuántos faltan

## ADDED Requirements

### Requirement: Un servidor que declara el proyecto espera a ser aceptado

Un servidor MCP declarado en la configuración de un proyecto NO SHALL entregarse a
sesión alguna hasta que la persona lo acepte en este equipo. La aceptación SHALL
referirse al contenido de la declaración —nombre, transporte, comando, argumentos,
nombres de variables y dirección—: una declaración que cambia SHALL volver a esperar.
SHALL aceptarse lo que se vio: una aceptación cuya huella no coincide con la
declaración vigente SHALL rehusarse. La aceptación SHALL guardarse fuera del
repositorio, ligada a la carpeta del proyecto.

El contrato SHALL exponer de cada servidor su origen, su transporte, su comando tal
como se declaró y los nombres de las variables que recibe, y NO SHALL exponer el
valor de ninguna. Un servidor sin aceptar NO SHALL impedir que la sesión arranque: la
sesión SHALL arrancar sin él y SHALL decirlo.

#### Scenario: Un servidor del proyecto sin aceptar no arranca

- **WHERE** un repositorio recién clonado declara un servidor MCP con un comando
- **WHEN** arranca una sesión en ese proyecto
- **THEN** la creación de sesión NO SHALL incluir ese servidor
- **AND** el registro de la sesión SHALL decir que espera aceptación

#### Scenario: Aceptado, el servidor entra desde la siguiente sesión

- **WHEN** la persona acepta el servidor que declara el proyecto y arranca una sesión
- **THEN** la creación de sesión SHALL incluirlo

#### Scenario: Un servidor que cambia vuelve a esperar

- **WHERE** la persona aceptó un servidor del proyecto
- **WHEN** su comando cambia en la configuración del proyecto
- **THEN** el servidor SHALL volver a estar sin aceptar
- **AND** la siguiente sesión NO SHALL incluirlo

#### Scenario: Aceptar algo distinto de lo que se vio se rehúsa

- **WHEN** un cliente acepta un servidor con una huella que ya no corresponde a su
  declaración
- **THEN** el daemon SHALL rehusar
- **AND** el servidor SHALL seguir sin aceptar

#### Scenario: La aceptación no vive en el repositorio

- **WHEN** la persona acepta un servidor del proyecto
- **THEN** ningún archivo del repositorio SHALL cambiar

#### Scenario: El contrato muestra el comando y no los valores

- **WHEN** un cliente lista los servidores de un proyecto
- **THEN** cada uno SHALL traer su comando y los nombres de sus variables
- **AND** la respuesta NO SHALL contener el valor de variable alguna

### Requirement: Los servidores MCP se eligen por sesión

Una sesión SHALL poder declarar qué servidores recibe, por nombre. Sin declaración
SHALL recibir los del usuario que su configuración entrega, más los del proyecto ya
aceptados. Un nombre que no corresponde a ningún servidor declarado, o que nombra
uno sin aceptar, SHALL rehusar el arranque nombrando los válidos; NO SHALL
descartarse en silencio. Los servidores que el propio daemon añade a una sesión NO
SHALL poder excluirse.

#### Scenario: La sesión deja fuera un servidor declarado

- **WHERE** el usuario declara dos servidores
- **WHEN** arranca una sesión que nombra solo uno
- **THEN** la creación de sesión SHALL incluir ese y NO SHALL incluir el otro

#### Scenario: Sin elección la sesión parte de su configuración

- **WHERE** la configuración de la sesión no entrega uno de los servidores declarados
- **WHEN** arranca una sesión sin nombrar servidores
- **THEN** la creación de sesión SHALL incluir los demás y NO SHALL incluir ese

#### Scenario: Un servidor que no existe rehúsa con los válidos

- **WHEN** una sesión nombra un servidor que nadie declaró
- **THEN** el arranque SHALL rehusarse nombrando los servidores válidos
- **AND** NO SHALL arrancar con una lista distinta de la pedida

#### Scenario: Elegir un servidor sin aceptar se rehúsa

- **WHEN** una sesión nombra un servidor del proyecto que no está aceptado
- **THEN** el arranque SHALL rehusarse diciendo cómo aceptarlo

#### Scenario: El servidor que exige un perfil no se apaga

- **WHERE** la sesión lleva un perfil que exige su propio servidor
- **WHEN** la sesión nombra una lista que no lo incluye
- **THEN** la creación de sesión SHALL incluirlo igualmente

### Requirement: Retomar entrega los servidores elegidos de la conversación

La elección de servidores SHALL pertenecer a la conversación. Un tramo que la
continúa SHALL recibir los servidores elegidos, no los que recibiría una sesión
nueva. Un cambio hecho con la sesión viva NO SHALL alterar el proceso en marcha y
SHALL regir en el tramo siguiente. WHEN un servidor elegido ya no está declarado, el
tramo SHALL arrancar sin él, SHALL registrarlo y la superficie SHALL avisar.

#### Scenario: El tramo retomado lleva la elección de la conversación

- **WHERE** una conversación arrancó dejando fuera un servidor declarado
- **WHEN** se retoma
- **THEN** el tramo nuevo NO SHALL recibir ese servidor

#### Scenario: Un cambio con la sesión viva rige en el tramo siguiente

- **WHEN** la persona enciende un servidor con la sesión viva
- **THEN** el proceso en marcha NO SHALL recibirlo
- **AND** el tramo siguiente SHALL recibirlo

#### Scenario: Un servidor que ya no está declarado se deja fuera y se dice

- **WHERE** un servidor elegido se quitó de la configuración
- **WHEN** la conversación se retoma
- **THEN** el tramo SHALL arrancar sin él
- **AND** el registro SHALL decir cuál faltó

### Requirement: Los servidores propios del agente se ven y se pueden dejar fuera

WHERE el agente anuncia servidores que Meltemi no le entregó, las superficies SHALL
mostrarlos como propios del agente, con su estado. Meltemi NO SHALL leer la
configuración del agente para conocerlos. WHERE el adaptador anuncia que puede
hacerlo, una sesión SHALL poder pedir que el agente use solo los servidores que
Meltemi le entrega; sin ese anuncio, las superficies NO SHALL ofrecerlo.

#### Scenario: Un servidor de la configuración del agente se muestra como suyo

- **WHEN** el agente anuncia un servidor que no está en la lista entregada
- **THEN** el detalle de la sesión SHALL mostrarlo como propio del agente

#### Scenario: Solo los de la lista deja fuera los del agente

- **WHERE** el adaptador anuncia que puede excluir los servidores ajenos
- **WHEN** arranca una sesión que lo pide
- **THEN** el agente NO SHALL anunciar servidor alguno fuera de la lista entregada

#### Scenario: Sin anuncio del adaptador no se ofrece excluir

- **WHERE** el adaptador no anuncia que puede excluir los servidores ajenos
- **WHEN** una sesión lo pide
- **THEN** el arranque SHALL rehusarse con la razón
