# gui-shell — delta

## MODIFIED Requirements

### Requirement: Dos acordes en el compositor: despachar ahora y encolar

En todo compositor de escritorio `Enter` SHALL enviar y `Shift+Enter` SHALL
insertar un salto de línea. Cuando la sesión espera una instrucción, `Enter` SHALL
enviarla como siguiente turno; cuando un turno está en vuelo, `Enter` SHALL
**encolarla** detrás de él y NO SHALL interrumpir nada. `Ctrl+Enter` (`Cmd+Enter`
en macOS) SHALL ser *despachar ahora* y `Ctrl+Shift+Enter` SHALL ser *encolar*.
Con un turno en vuelo, despachar ahora SHALL **relevar** —interrumpir el turno y
enviar la instrucción como su relevo—. En ese estado SHALL estar a la vista
«Encolar» e «Interrumpir y enviar», cada uno con su tecla en la afordancia `kbd`, y
con el compositor vacío NO SHALL ofrecerse ninguno de los dos. Los manejadores que
atienden `Ctrl+Enter` SHALL comprobar que `Shift` no está pulsado, de modo que los
dos acordes nunca disparen la misma acción. Una tecla que confirma una composición
IME NO SHALL enviar. El campo vacío SHALL decir qué hará `Enter` en el estado en que
está la sesión.

#### Scenario: Enter envía cuando la sesión espera

- **WHEN** la sesión espera una instrucción y se pulsa `Enter` con texto
- **THEN** el texto SHALL enviarse como siguiente turno
- **AND** el campo SHALL quedar vacío y con el foco

#### Scenario: Enter inicia la sesión nueva

- **WHEN** se pulsa `Enter` con texto en el compositor de una sesión nueva
- **THEN** la sesión SHALL iniciarse con ese texto

#### Scenario: Enter con un turno en vuelo encola

- **WHEN** un turno está en vuelo y se pulsa `Enter` con texto
- **THEN** la instrucción SHALL quedar encolada detrás del turno
- **AND** el turno en vuelo NO SHALL interrumpirse

#### Scenario: Mayús+Enter salta de línea

- **WHEN** se pulsa `Shift+Enter` en un compositor
- **THEN** SHALL insertarse un salto de línea
- **AND** nada SHALL enviarse

#### Scenario: Confirmar una composición no envía

- **WHILE** un método de entrada compone texto
- **WHEN** se pulsa `Enter` para confirmarlo
- **THEN** nada SHALL enviarse

#### Scenario: El campo dice lo que hará la tecla

- **WHILE** un turno está en vuelo
- **THEN** el campo vacío SHALL decir que `Enter` encola, y no que envía

#### Scenario: Ctrl+Enter despacha cuando la sesión espera

- **WHEN** la sesión espera una instrucción y se pulsa `Ctrl+Enter` con texto
- **THEN** el texto SHALL enviarse como siguiente turno
- **AND** el campo SHALL quedar vacío y con el foco

#### Scenario: Ctrl+Shift+Enter encola y nunca interrumpe

- **WHEN** un turno está en vuelo y se pulsa `Ctrl+Shift+Enter` con texto
- **THEN** la instrucción SHALL quedar encolada detrás del turno con su
  posición declarada
- **AND** el turno en vuelo NO SHALL interrumpirse

#### Scenario: Ctrl+Enter mientras trabaja avisa antes y releva

- **WHEN** un turno está en vuelo y hay texto en el compositor
- **THEN** SHALL estar a la vista «Interrumpir y enviar» y «Encolar», cada uno con
  su tecla
- **AND** pulsar `Ctrl+Enter` SHALL interrumpir el turno y enviar el texto como
  el siguiente

#### Scenario: Con el compositor vacío no hay nada que relevar

- **WHEN** un turno está en vuelo y el compositor está vacío
- **THEN** NO SHALL ofrecerse interrumpir y enviar
- **AND** ninguna tecla SHALL despachar ni encolar nada

#### Scenario: Los acordes viejos no se pisan

- **WHEN** se pulsa `Ctrl+Shift+Enter` en la paleta, en el compositor de
  llegada o en el de una sesión
- **THEN** NO SHALL dispararse la acción de `Ctrl+Enter`

### Requirement: La pregunta se contesta donde se escribe

Mientras una sesión espera una decisión, la zona del compositor SHALL presentar
la petición y sus opciones como un listado recorrible con teclado y activable
con Enter. Un rótulo genérico —permitir una vez, permitir durante la sesión,
permitir siempre, rechazar— SHALL decirse en el idioma de la superficie; cualquier
otro SHALL mostrarse tal como el agente lo envió. SHALL decidir por el mismo verbo
que la bandeja, y NO SHALL constituir una segunda cola. La tarjeta del transcript
SHALL conservarse: el registro es la verdad.

La aparición NO SHALL animar el layout: nada se mueve bajo el cursor mientras se
decide. WHERE las opciones no caben, el listado SHALL desplazarse dentro de sí
mismo y NO SHALL desplazar el panel.

La última opción SHALL ser una salida de texto libre, y su rótulo SHALL decir
qué hará realmente: interrumpir el turno y relevarlo con el texto. NO SHALL
presentarse como una respuesta a la pregunta mientras el protocolo de permisos
no transporte texto.

#### Scenario: La pregunta aparece en el compositor y se contesta con teclado

- **WHILE** una sesión espera una decisión
- **THEN** el compositor SHALL presentar sus opciones recorribles con teclado
- **AND** activar una SHALL decidir por el mismo verbo que la bandeja

#### Scenario: Un rótulo genérico se dice en el idioma de la superficie

- **WHEN** la petición ofrece «Allow once» como opción de permitir una vez
- **THEN** la conversación y la bandeja SHALL decirlo en el idioma de la superficie

#### Scenario: El rótulo propio del agente no se toca

- **WHEN** un agente pregunta con sus propias opciones
- **THEN** cada opción SHALL mostrarse tal como el agente la envió

#### Scenario: La pregunta aparece sin mover nada

- **WHEN** la petición llega
- **THEN** NO SHALL animarse el layout
- **AND** ningún control SHALL desplazarse bajo el cursor

#### Scenario: Muchas opciones se desplazan dentro del listado

- **WHERE** las opciones exceden el alto disponible
- **THEN** el listado SHALL desplazarse dentro de sí mismo
- **AND** el panel NO SHALL desplazarse

#### Scenario: La salida de texto libre dice lo que hará

- **WHEN** se ofrece la salida de texto libre
- **THEN** su rótulo SHALL decir que interrumpe el turno y lo releva con el texto
- **AND** NO SHALL presentarse como una respuesta a la pregunta

## ADDED Requirements

### Requirement: El enlace con el daemon se anuncia cuando cambia

La superficie SHALL tratar como un mismo enlace dos estados conectados con la misma
versión y el mismo extremo, y NO SHALL volver a sembrar ni vaciar nada por recibir el
segundo. Los datos que el daemon no notifica SHALL refrescarse en su lugar, sin
pasar por un estado vacío.

#### Scenario: Un permiso pendiente se queda quieto

- **WHILE** un permiso espera y la conexión sigue viva
- **THEN** su contador, su píldora y sus opciones SHALL permanecer a la vista
- **AND** activar una opción SHALL decidir en cualquier instante

#### Scenario: Reconectar sí reconcilia

- **WHEN** el enlace se pierde y vuelve, o cambia de extremo
- **THEN** la superficie SHALL descartar la cola anterior y pedir la actual

#### Scenario: Una sesión que termina dice si se puede reanudar

- **WHEN** el daemon afirma que una sesión terminó
- **THEN** la superficie SHALL consultar su registro una vez y ofrecer reanudarla si
  procede

### Requirement: Pedir y decidir un permiso no deja avisos

La llegada de un permiso y su decisión NO SHALL producir avisos dentro de la
superficie: su lugar es la conversación, la bandeja y el contador. La llamada de
atención del sistema operativo SHALL conservarse. Un permiso que vence SHALL avisar,
nombrando la sesión por su título.

#### Scenario: Doce permisos no apilan nada

- **WHEN** una sesión pide varios permisos y se deciden uno a uno
- **THEN** la superficie NO SHALL mostrar avisos por ellos

#### Scenario: El vencimiento nombra la sesión

- **WHEN** un permiso vence sin decisión
- **THEN** el aviso SHALL decir el título de la sesión y NO SHALL decir su
  identificador si tiene título

### Requirement: Un aviso repetido no se apila

Un aviso con el mismo texto y la misma consecuencia que otro todavía sin retirar
SHALL renovarlo, con la hora de la última vez, y NO SHALL añadir una segunda línea.

#### Scenario: El mismo error dos veces es una línea

- **WHEN** una operación falla dos veces con el mismo motivo
- **THEN** la superficie SHALL mostrar un solo aviso, con la hora de la última vez

### Requirement: Un fragmento sin contenido no ocupa lugar

Un fragmento de mensaje o de pensamiento que llega sin texto SHALL contarse en el
turno del agente y NO SHALL dibujar nada. La conversación NO SHALL mostrar el
contenido crudo de una actualización del agente que conoce.

#### Scenario: Pensar sin texto no pinta líneas

- **WHEN** el agente envía fragmentos de pensamiento vacíos
- **THEN** la conversación NO SHALL mostrar línea alguna por ellos
- **AND** el registro del operador SHALL conservarlos

### Requirement: La clase de operación se dice con palabras

Donde la superficie nombre la clase de una operación que espera permiso SHALL usar
una palabra del idioma de la superficie, y NO SHALL mostrar el identificador del
protocolo. Una clase desconocida SHALL conservar su nombre.

#### Scenario: La espera se explica en el idioma de la superficie

- **WHEN** una sesión espera permiso para una búsqueda
- **THEN** el compositor y la bandeja SHALL decir que es una búsqueda, sin el
  identificador `search`

### Requirement: La barra lateral cambia de ancho

El borde de la barra lateral SHALL ajustar su ancho arrastrándolo y con el teclado,
dentro de límites que conserven legible la barra y la vista, y SHALL recordarlo entre
ejecuciones. SHALL existir un gesto para volver al ancho por defecto. Plegada a su
riel, la barra NO SHALL ofrecer el ajuste y al desplegarse SHALL recuperar su ancho.

#### Scenario: El arrastre ajusta y se recuerda

- **WHEN** se arrastra el borde y se suelta
- **THEN** la barra SHALL quedar con ese ancho al volver a abrir la aplicación

#### Scenario: El teclado llega a los mismos límites

- **WHEN** el borde tiene el foco y se pulsan las flechas, Inicio o Fin
- **THEN** el ancho SHALL cambiar un paso, o ir al mínimo o al máximo

#### Scenario: La vista conserva su sitio

- **WHEN** la ventana se estrecha y el ancho recordado ya no cabe
- **THEN** la barra SHALL reducirse al máximo que la ventana admite
