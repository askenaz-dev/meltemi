# acp-session — delta

## ADDED Requirements

### Requirement: El id de la sesión del agente consta desde que se abre

`meltemid` SHALL registrar el id de la sesión del agente, y si el agente anunció
carga de sesiones, en cuanto el agente abre o carga la sesión: en el log de la sesión
y en el índice. NO SHALL esperar al cierre de la sesión. El índice reconstruido desde
el log SHALL conservar ambos datos. El registro NO SHALL contener material de
autenticación.

#### Scenario: Un turno que falla deja la conversación retomable
- **WHEN** el agente abre la sesión y su primer turno termina en error
- **THEN** los metadatos SHALL conservar el id de la sesión del agente
- **AND** una instrucción posterior SHALL retomar esa sesión del agente

#### Scenario: Una caída del daemon deja la conversación retomable
- **WHEN** el daemon termina de golpe con una sesión abierta y vuelve a arrancar
- **THEN** la conversación SHALL listarse en pausa
- **AND** su continuación SHALL ser retomar

#### Scenario: El índice reconstruido conserva el id del agente
- **WHEN** el índice falta y el log conserva la apertura de la sesión del agente
- **THEN** el registro reconstruido SHALL llevar el id y la capacidad de carga

### Requirement: Toda sesión es un tramo de una conversación

Cada sesión SHALL pertenecer a una conversación, identificada por el id de su primer
tramo (`conversationId`), que SHALL viajar en el evento de inicio, en el índice y en el
listado. Una sesión que continúa otra SHALL llevar el `conversationId` de aquella y
SHALL decir cómo la continúa: retomada, reintentada o con informe. Una sesión que no
continúa ninguna SHALL ser el primer tramo de su propia conversación. Los registros
anteriores SHALL seguir siendo válidos: la conversación de una cadena `resumedFrom`
ya escrita SHALL ser la de su raíz, sin migración. Una conversación NO SHALL tener más
de un tramo vivo. El id de cualquier tramo SHALL nombrar la conversación también al
detenerla: `session/cancel` SHALL alcanzar a su tramo vivo, y WHERE no hay ninguno NO
SHALL detener nada. Un registro cuyo id de sesión no es de los que el daemon acuña NO
SHALL ser tramo de ninguna conversación ni convertirse en una ruta.

#### Scenario: Tres tramos declaran una conversación
- **WHEN** una conversación se pausa y se continúa dos veces
- **THEN** sus tres tramos SHALL declarar el mismo `conversationId`
- **AND** ese id SHALL ser el del primero

#### Scenario: Una cadena anterior al cambio es una conversación
- **WHERE** el índice tiene dos sesiones enlazadas por `resumedFrom` y sin `conversationId`
- **THEN** ambas SHALL pertenecer a la conversación de la primera

#### Scenario: Detener por cualquier tramo alcanza al tramo vivo
- **WHERE** una conversación de tres tramos tiene vivo el tercero
- **WHEN** un cliente la detiene nombrando el segundo
- **THEN** el tercer tramo SHALL terminar con el motivo de una persona
- **AND** ninguna otra conversación SHALL detenerse

#### Scenario: Dos instrucciones a la vez abren un solo tramo
- **WHEN** dos clientes dirigen a la vez una conversación en pausa
- **THEN** SHALL abrirse un solo tramo
- **AND** la segunda instrucción SHALL encolarse en él

### Requirement: Una conversación sin proceso está en pausa y dice por qué

Una conversación cuyo último tramo no vive SHALL declararse en pausa (`paused`), nunca
terminada, con el motivo y el instante de la pausa. El motivo SHALL distinguir: espera
vencida, sin cliente, tope de esperas, gesto de la persona, apagado del daemon, caída
del daemon, turno único concluido, arranque fallido, turno fallido y salida del
proceso. Un arranque fallido, un turno fallido, la salida del proceso y una caída con
un turno en vuelo SHALL marcarse como fallo. La pausa NO SHALL dejar vivo el subproceso
del agente ni cambiar las cotas de la espera. Una conversación en pausa NO SHALL lanzar
un proceso hasta recibir una instrucción.

#### Scenario: La espera vencida pausa la conversación
- **WHEN** una sesión espera más que el tiempo configurado
- **THEN** su subproceso SHALL terminar y el tramo SHALL cerrar con ese motivo
- **AND** la conversación SHALL listarse en pausa con ese motivo

#### Scenario: El tope de esperas tiene su propio motivo
- **WHEN** una sesión entra en espera con el tope ya alcanzado
- **THEN** la conversación de la espera más antigua SHALL quedar en pausa por el tope
- **AND** ese motivo NO SHALL coincidir con el de una pausa pedida por la persona

#### Scenario: Pausar a mano no es un fallo
- **WHEN** la persona cancela una sesión que espera instrucciones
- **THEN** la conversación SHALL quedar en pausa por su gesto
- **AND** NO SHALL marcarse como fallo

#### Scenario: Un arranque fallido es una pausa con fallo
- **WHEN** el agente no llega a abrir la sesión
- **THEN** la conversación SHALL quedar en pausa marcada como fallo, con su causa

#### Scenario: Leer una conversación en pausa no lanza nada
- **WHEN** un cliente lista o lee el hilo de una conversación en pausa
- **THEN** NO SHALL lanzarse ningún subproceso de agente

### Requirement: Continuar responde en cuanto el tramo existe

WHERE quien dirige una conversación en pausa pide desacople, `session/direct` SHALL
responder en cuanto el tramo nuevo exista, con su id y el de la conversación, y SHALL
dejar el desenlace al flujo de eventos. Omitido, SHALL responder al terminar el turno,
con su resultado.

#### Scenario: Continuar desacoplado responde con el tramo
- **WHEN** un cliente dirige con desacople una conversación en pausa
- **THEN** la respuesta SHALL llegar antes de que el agente conteste el turno
- **AND** SHALL llevar el id del tramo nuevo y el de la conversación

#### Scenario: Sin pedirlo, continuar espera al turno
- **WHEN** un cliente dirige sin desacople una conversación en pausa
- **THEN** la respuesta SHALL llegar al terminar el turno, con su estado

### Requirement: Una instrucción aceptada se envía o consta como no enviada

El daemon SHALL registrar cada instrucción que acepta, tal como la persona la
escribió, en el momento de aceptarla: también la que abre un tramo, antes de lanzar el
agente. Cada prompt enviado SHALL nombrar la instrucción que lleva. Cuando un tramo
termina con instrucciones aceptadas y no enviadas, el daemon SHALL registrar cada una
como no enviada, con su texto y el motivo. El daemon NO SHALL enviar por su cuenta una
instrucción no enviada cuando la conversación continúa.

#### Scenario: El arranque falla y el mensaje consta
- **WHEN** el arranque de un tramo falla antes del primer prompt
- **THEN** el log SHALL contener la instrucción que lo abrió, entera, como no enviada

#### Scenario: Lo encolado al detener consta como no enviado
- **WHILE** una sesión tiene dos instrucciones encoladas
- **WHEN** la persona detiene la sesión
- **THEN** el log SHALL registrar las dos como no enviadas, en su orden

#### Scenario: Lo que no salió no se envía solo
- **WHEN** una conversación con una instrucción no enviada se continúa con otra
- **THEN** el tramo nuevo SHALL enviar solo la nueva

#### Scenario: El prompt nombra su instrucción aunque el texto cambie
- **WHEN** la instrucción trae referencias que el daemon expande
- **THEN** el registro del prompt enviado SHALL nombrar esa instrucción
- **AND** un cliente SHALL poder emparejarlos sin comparar sus textos

### Requirement: El fallo lleva su causa como el agente la dio

El evento de error de una sesión SHALL decir en qué fase ocurrió: lanzamiento, saludo,
apertura, turno o salida del proceso. WHERE el agente entregó una causa estructurada,
el evento SHALL llevarla entera —su clase, su capa, su detalle y su remedio— sin
reescribirla. WHERE no la entregó, SHALL llevar su mensaje como detalle. El evento NO
SHALL llevar la salida de error del proceso ni valores del entorno.

#### Scenario: La causa del adaptador llega entera
- **WHEN** el adaptador rehúsa abrir la sesión con una clase, un detalle y un remedio
- **THEN** el evento de error SHALL llevar esos tres campos como llegaron

#### Scenario: Un agente sin causa estructurada conserva su mensaje
- **WHEN** un agente responde con un error que solo trae un mensaje
- **THEN** el evento de error SHALL llevar ese mensaje como detalle

#### Scenario: El error dice en qué fase ocurrió
- **WHEN** el proceso del agente termina a mitad de un turno
- **THEN** el evento de error SHALL nombrar la salida del proceso como fase

### Requirement: El tramo que continúa conserva la postura de la conversación

Un tramo que continúa una conversación SHALL correr con el mismo agente y la misma
configuración, con el modelo y el esfuerzo que el agente confirmó por última vez en
ella, con los servidores MCP que recibiría una sesión nueva, y con un punto de
restauración tomado en las mismas condiciones que al abrir. Su evento de inicio SHALL
decir el modelo y el esfuerzo con que arranca.

#### Scenario: El tramo retomado recibe los servidores MCP declarados
- **WHERE** la configuración declara un servidor MCP que el agente admite
- **WHEN** una conversación en pausa se retoma
- **THEN** el tramo nuevo SHALL entregar ese servidor al agente

#### Scenario: El modelo cambiado en vivo rige al retomar
- **WHERE** la persona cambió el modelo con la sesión abierta y el agente lo confirmó
- **WHEN** la conversación se pausa y se retoma
- **THEN** el tramo nuevo SHALL arrancar con ese modelo y SHALL decirlo

#### Scenario: Retomar toma un punto de restauración
- **WHEN** una conversación en pausa se retoma en un repositorio con historia
- **THEN** el tramo nuevo SHALL tener su punto de restauración

### Requirement: Continuar con el registro lleva un informe de hechos

WHERE la continuación de una conversación es con informe, el daemon SHALL componer un
informe de traspaso solo con el registro de esa conversación: las instrucciones de la
persona que se enviaron, sus decisiones de permiso, los archivos cambiados, el último
mensaje del agente y dónde está el registro. Una instrucción aceptada y no enviada NO
SHALL estar en el informe, ni en el que compone el daemon ni en el que entrega por
contrato. El informe SHALL estar acotado y SHALL decir cuánto falta. El daemon SHALL entregarlo por contrato antes de enviar nada, SHALL aceptar el
texto que la persona dejó o ninguno, y SHALL registrar en el tramo nuevo el informe
que viajó. El daemon NO SHALL leer lo que el agente guarda en su disco, y el informe NO
SHALL salir de un modelo.

#### Scenario: El informe se lee antes de enviar
- **WHEN** un cliente pide el informe de una conversación cuyo agente no retoma
- **THEN** la respuesta SHALL llevar el informe y cuántas líneas tiene
- **AND** NO SHALL abrirse ningún tramo

#### Scenario: El informe editado es el que viaja
- **WHEN** la persona continúa con un informe que editó
- **THEN** el primer prompt del tramo nuevo SHALL llevar ese texto y no el compuesto

#### Scenario: Sin informe también se continúa
- **WHEN** la persona continúa pidiendo que no viaje informe
- **THEN** el tramo nuevo SHALL abrirse solo con su instrucción

#### Scenario: El informe solo cuenta lo que está en el registro
- **WHEN** el daemon compone el informe
- **THEN** cada línea SHALL salir de un evento del registro de la conversación

#### Scenario: Lo que no salió no viaja en el informe
- **WHERE** una persona detuvo una sesión con una instrucción encolada
- **WHEN** el daemon compone el informe de esa conversación
- **THEN** el informe NO SHALL contener la instrucción que no se envió

## MODIFIED Requirements

### Requirement: Dirección de una sesión existente

El daemon SHALL aceptar instrucciones dirigidas a una sesión existente
(`session/direct`), nombrada por su id o por el de cualquier tramo de su conversación:
sobre una sesión que ejecuta un turno la instrucción SHALL encolarse y despacharse
como el siguiente turno de la misma sesión del agente al concluir el turno en curso,
sin interrumpirlo; sobre una sesión viva que espera instrucciones SHALL despacharse de
inmediato como su siguiente turno; sobre una conversación en pausa SHALL abrirse un
tramo nuevo con la instrucción como prompt, por la continuación que el daemon declara
para ella: retomar la sesión del agente, reintentar un arranque que no llegó a
abrirla, o continuar con el registro. La respuesta SHALL decir cuál de ellas ocurrió.
Sobre una sesión inexistente, o viva y que no admite dirección, MUST rehusarse con
diagnóstico y remedio. WHERE la configuración con que corrió ya no resuelve al mismo
agente y al mismo comando, MUST rehusarse antes de pasar ningún entorno al agente.
Esto SHALL valer también para la sesión que corrió con el comando que fija la
configuración del proyecto, sin perfil ni id de catálogo: el comando del registro SHALL
compararse con el que esa configuración lanza ahora, y un comando que solo nombra el
registro NO SHALL lanzarse.
WHERE la abrió un flujo del método y su agente no reanuda, MUST rehusarse diciendo que
se continúa desde su flujo. WHERE la sesión corrió con la postura propia de su flujo,
MUST rehusarse igual aunque su agente reanude, y NO SHALL listarse como reanudable. Cada instrucción MUST registrarse en el log de sesión al
encolarse y al despacharse, y el verbo SHALL ser consumible desde todas las
superficies por igual.

#### Scenario: Instrucción a una sesión activa se despacha como siguiente turno
- **WHEN** un cliente dirige una instrucción a una sesión activa
- **THEN** la instrucción SHALL encolarse sin interrumpir el turno en curso
- **AND** al concluir ese turno SHALL despacharse como el siguiente prompt de la misma sesión del agente
- **AND** el encolado y el despacho SHALL constar en el JSONL

#### Scenario: Instrucción a una sesión que espera se despacha de inmediato
- **WHEN** un cliente dirige una instrucción a una sesión en espera
- **THEN** SHALL despacharse como su siguiente turno sin aguardar a que concluya
  nada
- **AND** el encolado y el despacho SHALL constar en el JSONL

#### Scenario: Instrucción a una sesión reanudable la reanuda
- **WHEN** un cliente dirige una instrucción a una conversación en pausa cuyo agente anunció capacidad de reanudación
- **THEN** el daemon SHALL reanudar esa sesión del agente con la instrucción como prompt
- **AND** la sesión nueva SHALL quedar enlazada a la original como reanudación, en la misma conversación

#### Scenario: Instrucción tras un arranque fallido lo reintenta
- **WHEN** un cliente dirige una instrucción a una conversación cuyo único tramo no llegó a abrir la sesión del agente
- **THEN** el daemon SHALL abrir un tramo nuevo con el mismo agente y la misma configuración
- **AND** la respuesta SHALL decir que reintentó

#### Scenario: Instrucción a un agente que no reanuda continúa con el registro
- **WHEN** un cliente dirige una instrucción a una conversación en pausa cuyo agente no anunció capacidad de reanudación
- **THEN** el daemon SHALL abrir una sesión nueva del mismo agente con el informe de traspaso
- **AND** la respuesta SHALL decir que continuó con el registro, y NO SHALL decir que reanudó

#### Scenario: El id de un tramo antiguo alcanza al último
- **WHEN** un cliente dirige una instrucción con el id del primer tramo de una conversación de tres
- **THEN** el daemon SHALL continuar desde el último tramo
- **AND** NO SHALL abrir una rama desde el primero

#### Scenario: Un arranque fallido no degrada la continuación
- **WHERE** una conversación retomable tuvo un intento de retomar que falló al arrancar
- **WHEN** un cliente la dirige de nuevo
- **THEN** el daemon SHALL retomar desde el último tramo que abrió sesión del agente

#### Scenario: Sesión no dirigible rehúsa con remedio
- **IF** la sesión no existe
- **THEN** la dirección SHALL rehusarse con diagnóstico
- **AND** el remedio SHALL orientar a listar las sesiones disponibles

#### Scenario: Una configuración que ya no existe detiene la continuación
- **WHERE** la configuración con que corrió una conversación ya no está en la flota
- **WHEN** un cliente la dirige
- **THEN** el daemon SHALL rehusar antes de lanzar el agente y SHALL nombrar la configuración que falta
- **AND** NO SHALL continuarla con otra configuración

#### Scenario: Un registro no decide qué comando se lanza
- **WHERE** el registro de una conversación nombra un comando que la configuración del proyecto no lanza
- **WHEN** un cliente la dirige
- **THEN** el daemon SHALL rehusar como ante una configuración que ya no existe
- **AND** NO SHALL lanzar ningún agente ni abrir ningún tramo

#### Scenario: Una sesión con postura propia no se continúa con una instrucción
- **WHERE** una sesión de `explore` terminó y su agente anuncia carga
- **WHEN** un cliente la dirige
- **THEN** el daemon SHALL rehusar diciendo que se continúa desde su flujo
- **AND** la conversación SHALL declarar la continuación `none`

#### Scenario: Una sesión de un flujo del método no se reintenta
- **WHERE** una sesión la abrió un flujo del método y su agente no reanuda
- **WHEN** un cliente la dirige
- **THEN** el daemon SHALL rehusar diciendo que se continúa desde su flujo

#### Scenario: Dirigir no interrumpe ni cancela
- **WHILE** una sesión ejecuta su turno
- **WHEN** llegan instrucciones dirigidas
- **THEN** el turno en curso SHALL continuar intacto
- **AND** la cancelación SHALL seguir siendo un verbo distinto y explícito
