# gui-shell — delta

## ADDED Requirements

### Requirement: El compositor de una conversación nunca se retira

El compositor de una conversación abierta por una persona SHALL estar siempre
presente y utilizable, viva o en pausa. Mientras está en pausa SHALL decir con
palabras, antes de enviar, qué hará una instrucción, según lo que el daemon declara:
retomar la conversación con el agente, reintentar un arranque que falló, o continuar
con un informe del registro porque el agente no retoma. El control de envío SHALL
nombrar esa acción. La superficie NO SHALL decidir por su cuenta cuál de las tres
corresponde, y NO SHALL presentar una continuación con informe como si el agente
recordara.

WHERE la continuación es con informe, la superficie SHALL ofrecer leerlo y editarlo
antes de enviar, y enviar sin él. WHERE una carga fue rehusada, SHALL ofrecer
reintentar y continuar con informe. WHERE la configuración ya no existe, SHALL decirlo
y ofrecer continuar en una conversación nueva. La autonomía SHALL seguir visible y
elegible en la pausa, y subirla SHALL pedir confirmación.

#### Scenario: Una conversación en pausa se retoma escribiendo
- **WHEN** se abre una conversación en pausa cuyo agente retoma
- **THEN** el compositor SHALL aceptar texto y SHALL decir que el agente la retomará
- **AND** enviar SHALL continuar la misma conversación, en la misma pestaña

#### Scenario: Tras un arranque fallido se ofrece reintentar
- **WHEN** el agente de una conversación no llegó a arrancar
- **THEN** el compositor SHALL decir la causa y que el mensaje no se envió
- **AND** SHALL ofrecer reintentar sin volver a escribirlo

#### Scenario: Un agente que no retoma continúa con un informe
- **WHEN** se abre una conversación en pausa cuyo agente no anuncia carga
- **THEN** el compositor SHALL decir que el agente empezará de nuevo con un informe
- **AND** SHALL ofrecer leer el informe antes de enviar

#### Scenario: El informe se edita antes de enviar
- **WHEN** la persona edita el informe y envía
- **THEN** la conversación SHALL continuar con el texto editado

#### Scenario: La autonomía se baja antes de retomar
- **WHEN** la persona elige «Pregunta todo» en una conversación en pausa y envía
- **THEN** el tramo nuevo SHALL arrancar en ese modo
- **AND** el compositor SHALL haberlo dicho antes de enviar

### Requirement: La conversación se lee como un solo hilo

La superficie SHALL mostrar una conversación como un solo hilo, de su primer tramo al
último, leído por contrato. Entre dos tramos SHALL dibujar un separador que diga
desde cuándo estuvo en pausa, por qué, cuándo continuó y cómo: retomada, reintentada
o con informe. El separador SHALL decir el modelo y el esfuerzo con que continuó, y
cuántas reglas de la conversación siguen vigentes o que se perdieron. Una
conversación SHALL ocupar una sola pestaña y una sola entrada en toda lista, y SHALL
contar como un solo participante de su trabajo. Continuarla NO SHALL abrir otra
pestaña, mover el foco ni sumar un participante.

#### Scenario: Dos pausas, un hilo
- **WHEN** se abre una conversación de tres tramos
- **THEN** SHALL verse el historial de los tres en orden, con dos separadores
- **AND** cada separador SHALL decir el motivo de su pausa

#### Scenario: Retomar no abre otra pestaña
- **WHEN** la persona envía una instrucción a una conversación en pausa
- **THEN** la respuesta del agente SHALL aparecer en la misma pestaña, bajo un separador
- **AND** la tira de pestañas SHALL conservar el mismo número de pestañas

#### Scenario: Una pestaña guardada con un tramo antiguo abre la conversación
- **WHEN** el estado guardado nombra el primer tramo de una conversación de tres
- **THEN** la pestaña SHALL mostrar la conversación entera

#### Scenario: El separador de un informe dice que el agente empezó de nuevo
- **WHEN** una conversación continuó con un informe de traspaso
- **THEN** su separador SHALL decirlo con palabras distintas de las de retomar

### Requirement: En pausa se dice con glifo y palabra

Donde la superficie declara el estado de una conversación SHALL declarar la pausa con
su glifo y su palabra, nunca con color solo, y NO SHALL declararla terminada ni
interrumpida. Una pausa marcada como fallo SHALL llevar el glifo y la palabra del
fallo. La cabecera SHALL decir desde cuándo está en pausa. El gesto que cierra el
proceso de una conversación que espera SHALL llamarse pausar, y su confirmación SHALL
decir que la conversación queda y se retoma al escribir.

#### Scenario: Una conversación sin proceso no se lee como terminada
- **WHEN** el tramo de una conversación termina por inactividad
- **THEN** la pestaña, la lista y la cabecera SHALL declararla en pausa con glifo y palabra
- **AND** ninguna SHALL decir «finalizada»

#### Scenario: Un fallo se distingue de una pausa
- **WHEN** el agente de una conversación no arranca
- **THEN** su entrada SHALL llevar el glifo y la palabra del fallo

#### Scenario: Pausar dice lo que queda
- **WHEN** la persona pide pausar una conversación que espera
- **THEN** la confirmación SHALL decir que el proceso se cierra y la conversación se retoma al escribir

### Requirement: El fallo se dice en palabras y el texto del agente queda a un gesto

Cuando un tramo falla, la conversación SHALL decir qué pasó en el idioma de la
superficie, eligiendo la frase por la clase y la fase que el daemon registró, y NO
SHALL deducirla del texto del detalle. El texto que el agente dio —su detalle y su
remedio— SHALL quedar a un gesto del fallo, literal, marcado como texto del agente y
saneado como tal, con acceso al registro. WHERE el registro es anterior y no trae la
causa, SHALL mostrarse lo que guarda.

#### Scenario: La frase sale de la clase registrada
- **WHEN** el log registra un fallo en la fase de saludo con la clase `provider_handshake_failed`
- **THEN** la conversación SHALL decir que no se pudo abrir la sesión con el CLI
- **AND** NO SHALL decir que el CLI rechazó la conexión

#### Scenario: El texto del agente se despliega en su sitio
- **WHEN** la persona activa «Ver lo que dijo el agente»
- **THEN** SHALL verse el detalle y el remedio tal como el agente los dio
- **AND** SHALL ofrecerse abrir el registro

#### Scenario: Un registro anterior sigue leyéndose
- **WHEN** se abre una conversación cuyo error se registró sin causa estructurada
- **THEN** la conversación SHALL decir que falló y SHALL mostrar el detalle guardado

### Requirement: Un mensaje que no salió se reenvía con un gesto

Una instrucción que el daemon registró como no enviada SHALL mostrarse en la
conversación con esa palabra y su motivo, y NO SHALL mostrarse como encolada. Mientras
nada se haya enviado después, SHALL ofrecer reenviarla y llevar su texto al compositor
para editarlo. Reenviar SHALL continuar la conversación por la continuación que
corresponda.

#### Scenario: El mensaje que no salió no queda encolado
- **WHEN** el arranque falla con una instrucción aceptada
- **THEN** su burbuja SHALL decir que no se envió y por qué
- **AND** NO SHALL decir «encolada»

#### Scenario: Reenviar reintenta con el mismo texto
- **WHEN** la persona activa «Reenviar» en una instrucción no enviada
- **THEN** la conversación SHALL continuar con ese texto
- **AND** el compositor SHALL conservar lo que tuviera escrito

#### Scenario: Lo antiguo no ofrece reenviar
- **WHERE** una instrucción no enviada va seguida de otra que sí se envió
- **THEN** la primera NO SHALL ofrecer reenviarla

### Requirement: La cabecera y la pestaña dicen el día

La cabecera de una conversación SHALL decir cuándo empezó con día y hora, y cualquier
instante que la superficie muestre de una conversación —inicio, pausa, continuación—
SHALL llevar el día cuando no es el de hoy y el año cuando no es el actual, formateado
con el idioma de la aplicación.

#### Scenario: Una conversación de otro día lleva su fecha
- **WHEN** se abre una conversación que empezó en agosto
- **THEN** la cabecera SHALL decir el día, el mes y la hora en que empezó

#### Scenario: Una conversación de hoy lleva solo la hora
- **WHEN** se abre una conversación que empezó hoy
- **THEN** la cabecera SHALL decir la hora sin repetir el día

## MODIFIED Requirements

### Requirement: Las pestañas y listas nombran el trabajo

Donde la superficie nombra una sesión —pestañas, lista de sesiones, encabezado
del detalle, árbol y recientes— SHALL mostrar su título cuando lo tenga, con la
identidad del agente conservada como marca visual. El identificador de la
sesión NO SHALL desaparecer: SHALL permanecer accesible junto al título o en el
texto emergente, que además SHALL seguir diciendo el proyecto al que pertenece.
Una sesión sin título SHALL nombrarse con su agente y el momento en que empezó, con
el día cuando no es el de hoy, sin sustituto inventado.

#### Scenario: La pestaña dice de qué trata la sesión

- **WHEN** una sesión con título está abierta en una pestaña
- **THEN** el rótulo de la pestaña SHALL ser su título
- **AND** el identificador completo y el proyecto SHALL seguir en su texto
  emergente

#### Scenario: Una sesión sin título se nombra como antes

- **WHEN** una sesión carece de título
- **THEN** SHALL nombrarse con su agente y el momento en que empezó

#### Scenario: Una pestaña sin título de otro día lleva la fecha

- **WHEN** una sesión sin título empezó un día anterior
- **THEN** su rótulo SHALL decir el agente, el día y la hora

### Requirement: Desconexión ruidosa y streaming honesto
La GUI SHALL señalar de forma ruidosa la pérdida de conexión con el daemon,
advirtiendo que los permisos pendientes se denegarán mientras no haya cliente,
y SHALL reintentar con backoff. Si la caída ocurre durante un turno en
streaming, el transcript MUST congelarse con una marca de corte preservando el
scrollback; al reconectar, si la sesión ya no existe, la GUI MUST informar que el
turno se perdió con la caída y que la conversación quedó en pausa, y no presentar
el transcript como si ese turno fuera a seguir.

#### Scenario: Caída durante el streaming
- **WHEN** el daemon se vuelve inalcanzable mientras una sesión emite eventos
- **THEN** el transcript SHALL congelarse con una marca de corte etiquetada
- **AND** la señal de daemon caído SHALL elevarse con prioridad máxima

#### Scenario: Reconexión a un daemon sin la sesión
- **WHEN** la reconexión llega a un daemon donde la sesión observada ya no existe
- **THEN** la GUI SHALL informar que el turno se perdió con la caída
- **AND** SHALL NOT presentar el transcript como si ese turno fuera a seguir
- **AND** el compositor SHALL ofrecer continuar la conversación como cualquier otra en pausa
