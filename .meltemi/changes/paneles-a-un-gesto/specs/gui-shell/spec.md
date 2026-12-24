# gui-shell — delta

## ADDED Requirements

### Requirement: La sesión tiene un panel lateral que se abre a demanda

La pantalla de sesión SHALL poder mostrar, a la derecha de la conversación, un
panel con su propia tira de pestañas. El panel SHALL nacer cerrado y SHALL
abrirse solo por un gesto de la persona. La conversación SHALL conservar un
ancho mínimo, y el compositor SHALL seguir bajo ella con las preguntas de
permiso. El borde del panel SHALL ajustar su ancho con el puntero y con el
teclado dentro de sus límites, con nombre accesible y valor declarado, y el
ancho SHALL recordarse entre arranques. WHERE el área no da para el mínimo de la
conversación y el del panel, el panel SHALL abrirse sobre la conversación con un
control visible para volver a ella, y Esc SHALL cerrarlo. Cada conversación
SHALL recordar qué pestañas tenía abiertas y cuál estaba al frente. Abrir,
cerrar o ajustar el panel NO SHALL animar el layout.

#### Scenario: El panel nace cerrado

- **WHEN** se abre una conversación por primera vez
- **THEN** la conversación SHALL ocupar todo el ancho de la pantalla de sesión

#### Scenario: Abrir el panel no toca el compositor

- **WHEN** la persona abre una pestaña del panel con una pregunta de permiso en espera
- **THEN** la pregunta SHALL seguir en el compositor, bajo la conversación

#### Scenario: La conversación no baja de su mínimo

- **WHEN** la persona arrastra el borde del panel hacia la conversación
- **THEN** el panel SHALL dejar de crecer cuando la conversación llega a su ancho mínimo

#### Scenario: En una ventana estrecha se abre encima

- **WHERE** el área no da para los dos mínimos
- **WHEN** la persona abre una pestaña del panel
- **THEN** el panel SHALL cubrir la conversación y ofrecer volver a ella
- **AND** Esc SHALL cerrarlo

#### Scenario: Cada conversación recuerda su panel

- **WHERE** una conversación tenía abiertas Cambios y Archivos, con Cambios al frente
- **WHEN** la persona va a otra conversación y vuelve
- **THEN** el panel SHALL mostrar las dos pestañas con Cambios al frente

#### Scenario: El borde se mueve con el teclado

- **WHEN** el borde del panel tiene el foco y se pulsan las flechas, Inicio o Fin
- **THEN** el ancho SHALL cambiar un paso, o ir a su mínimo o a su máximo

### Requirement: Un menú abre lo que falta en el panel

La cabecera de la sesión, con el panel cerrado, y la tira de pestañas del panel,
con él abierto, SHALL ofrecer un control que abre un menú con lo que se puede
mostrar en el panel. Cada entrada SHALL llevar su nombre y, si lo tiene, su
acorde. El menú SHALL recorrerse con las flechas, activarse con Enter y cerrarse
con Esc devolviendo el foco al control. Las mismas acciones SHALL estar en la
paleta. Una entrada cuya capacidad no existe en la instalación NO SHALL
dibujarse. Un acorde SHALL abrir su pestaña y darle el foco; pulsado con el foco
en ella, SHALL devolverlo al compositor y NO SHALL cerrarla. Los atajos de una
sola tecla del armazón NO SHALL actuar con el foco dentro del panel.

#### Scenario: El menú se recorre con el teclado

- **WHEN** la persona abre el menú y pulsa la flecha abajo dos veces y Enter
- **THEN** SHALL abrirse la tercera entrada en el panel

#### Scenario: Esc devuelve el foco

- **WHEN** el menú está abierto y la persona pulsa Esc
- **THEN** el menú SHALL cerrarse y el foco SHALL volver al control que lo abrió

#### Scenario: El acorde abre y enfoca

- **WHEN** la persona pulsa el acorde de Cambios con el panel cerrado
- **THEN** el panel SHALL abrirse con Cambios al frente y con el foco

#### Scenario: El mismo acorde vuelve a escribir

- **WHILE** el foco está en la pestaña Cambios
- **WHEN** la persona pulsa el acorde de Cambios
- **THEN** el foco SHALL volver al compositor
- **AND** la pestaña SHALL seguir abierta

#### Scenario: Lo que no existe no se ofrece

- **WHERE** la instalación no tiene terminal en el panel
- **WHEN** se abre el menú
- **THEN** NO SHALL mostrar la entrada Terminal

#### Scenario: Un dígito no cambia de vista desde el panel

- **WHILE** el foco está dentro del panel
- **WHEN** la persona pulsa un dígito
- **THEN** la vista del armazón NO SHALL cambiar

### Requirement: Cambios muestra lo que la sesión cambió

La pestaña Cambios SHALL listar los archivos que cambiaron en el árbol de la
sesión desde su punto de restauración, cada uno con su clase en signo y palabra
y sus líneas añadidas y quitadas, y SHALL mostrar el diff del archivo elegido.
SHALL decir desde cuándo compara y que incluye lo que la persona cambió en la
carpeta desde entonces. SHALL actualizarse cuando termina una herramienta que
cambia archivos y a demanda. Desde un archivo la persona SHALL poder abrirlo en
su editor, mencionarlo en el compositor y copiar su ruta. WHERE la sesión no
tiene punto de restauración, la pestaña SHALL listar los archivos que el agente
tocó según el registro y SHALL decir por qué no hay diff. WHERE un diff excede
el tope, SHALL decirlo con palabras.

#### Scenario: La lista dice qué cambió y cuánto

- **WHERE** la sesión añadió un archivo y modificó otro
- **WHEN** la persona abre Cambios
- **THEN** SHALL ver los dos archivos con su clase y sus líneas añadidas y quitadas

#### Scenario: Elegir un archivo muestra su diff

- **WHEN** la persona elige un archivo de la lista
- **THEN** la pestaña SHALL mostrar su diff sin salir de la sesión

#### Scenario: Una escritura nueva aparece sola

- **WHILE** Cambios está abierta
- **WHEN** el agente termina de editar un archivo
- **THEN** la lista SHALL incluirlo sin que la persona actualice

#### Scenario: Sin punto de restauración se dice

- **WHERE** la carpeta de la sesión no tiene punto de restauración
- **WHEN** la persona abre Cambios
- **THEN** SHALL listar los archivos que el agente tocó
- **AND** SHALL decir que no hay diff y por qué

#### Scenario: Mencionar lleva la ruta al compositor

- **WHEN** la persona menciona un archivo desde Cambios
- **THEN** su ruta SHALL quedar en el compositor
- **AND** nada SHALL enviarse

### Requirement: Archivos y Registro se leen junto a la conversación

La pestaña Archivos SHALL mostrar el árbol del proyecto, una búsqueda y un
lector de solo lectura, y SHALL ofrecer abrir el archivo en el Editor y en el
editor de la persona. Una ruta activada en la conversación SHALL abrirse en esa
pestaña. La pestaña Registro SHALL mostrar el registro de la sesión con la
conversación a la vista, y la cabecera NO SHALL llevar un conmutador que
sustituya una lectura por la otra.

#### Scenario: Un archivo se lee sin salir de la conversación

- **WHEN** la persona elige un archivo en Archivos
- **THEN** su contenido SHALL mostrarse en el panel
- **AND** la conversación SHALL seguir a la vista

#### Scenario: Una ruta de la conversación se abre en el panel

- **WHEN** la persona activa la ruta de un archivo en una fila de herramienta
- **THEN** el archivo SHALL abrirse en la pestaña Archivos

#### Scenario: El registro acompaña a la conversación

- **WHEN** la persona abre Registro
- **THEN** el registro y la conversación SHALL verse a la vez

### Requirement: Tareas reúne lo que corre además del turno

La pestaña Tareas SHALL listar los trabajadores que la sesión lanzó, con su
estado en glifo y palabra, su agente y su rama, y con abrir y detener; los
participantes de un trabajo con varios agentes; y los mensajes en cola, con
quitar. La cabecera de la sesión SHALL mostrar su cuenta como acceso a la
pestaña y SHALL ocupar una sola fila. El panel del coordinador NO SHALL ocupar
alto entre la cabecera y la conversación.

#### Scenario: Los trabajadores se ven en Tareas

- **WHERE** un coordinador lanzó dos trabajadores
- **WHEN** la persona abre Tareas
- **THEN** SHALL ver los dos con su estado, su agente y su rama

#### Scenario: La conversación empieza bajo la cabecera

- **WHERE** un coordinador tiene trabajadores en marcha
- **WHEN** se abre su sesión
- **THEN** entre la cabecera y la conversación NO SHALL haber otra franja

#### Scenario: La cuenta lleva a la pestaña

- **WHEN** la persona activa la cuenta de tareas de la cabecera
- **THEN** el panel SHALL abrirse con Tareas al frente

#### Scenario: Un mensaje en cola se quita desde Tareas

- **WHEN** la persona quita un mensaje de la cola
- **THEN** el mensaje NO SHALL enviarse al terminar el turno
