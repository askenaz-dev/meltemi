# gui-shell — delta

## ADDED Requirements

### Requirement: El panel ofrece una terminal de la persona

El panel lateral del escritorio SHALL ofrecer una terminal con el shell de la
persona, abierta en el árbol de la sesión. La terminal SHALL correr en la
aplicación de escritorio y NO SHALL ser una capacidad del daemon. El shell SHALL
elegirse en los ajustes de la persona, con un valor por plataforma, y NO SHALL
leerse de los archivos de un proyecto. La persona SHALL poder abrir varias, con
un tope, cada una en su pestaña. La salida NO SHALL guardarse en disco. Cerrar
una terminal SHALL terminar su shell y lo que cuelgue de él, y SHALL pedir
confirmación cuando hay algo corriendo. Los colores SHALL salir de los tokens
del design system y la terminal SHALL ajustarse al ancho del panel.

#### Scenario: La terminal se abre en la carpeta de la sesión

- **WHEN** la persona abre una terminal desde una sesión que corre en un worktree
- **THEN** el shell SHALL arrancar con ese worktree como carpeta de trabajo

#### Scenario: El shell no se toma del proyecto

- **WHERE** un archivo del proyecto nombra un shell
- **WHEN** la persona abre una terminal
- **THEN** SHALL arrancar el shell de los ajustes de la persona

#### Scenario: Cerrar termina lo que corría

- **WHERE** la terminal tiene un proceso en marcha
- **WHEN** la persona confirma cerrarla
- **THEN** el shell y ese proceso SHALL terminar

#### Scenario: El tope de terminales se dice

- **WHEN** la persona pide abrir una terminal más allá del tope
- **THEN** la superficie SHALL rehusar diciendo el tope

#### Scenario: Nada queda en disco

- **WHEN** la aplicación se cierra tras usar una terminal
- **THEN** su salida NO SHALL quedar en ningún archivo de Meltemi

### Requirement: La terminal no es del agente

Lo que la persona escribe en la terminal NO SHALL pasar por el proxy de permisos
y NO SHALL anotarse en el registro de la sesión. NO SHALL existir verbo del
contrato, herramienta ni evento por el que un agente o el daemon escriban en la
terminal o lean su salida. La superficie SHALL decirlo la primera vez que se
abre una terminal. El único paso de la terminal a la conversación SHALL ser un
gesto de la persona que lleva el texto seleccionado al compositor, sin enviarlo.

#### Scenario: Un comando tecleado no pide permiso

- **WHEN** la persona ejecuta un comando en la terminal
- **THEN** la cola de permisos NO SHALL recibir ninguna petición
- **AND** el registro de la sesión NO SHALL ganar ningún evento

#### Scenario: El contrato no alcanza la terminal

- **WHEN** se recorren los métodos del contrato entre clientes y daemon
- **THEN** ninguno SHALL escribir en una terminal del escritorio ni leerla

#### Scenario: La primera vez se dice de quién es

- **WHEN** la persona abre una terminal por primera vez
- **THEN** la superficie SHALL decir que lo escrito no pasa por los permisos ni queda en el registro

#### Scenario: Enviar al compositor no envía

- **WHEN** la persona selecciona texto de la terminal y lo envía al compositor
- **THEN** el texto SHALL quedar en el compositor como una cita
- **AND** ningún mensaje SHALL enviarse al agente

### Requirement: La terminal conserva sus teclas y cuida lo que se pega

Con el foco en la terminal, las teclas SHALL llegar al shell: Esc NO SHALL
cerrar el panel ni la sesión y los atajos de una sola tecla del armazón NO SHALL
actuar. El acorde de la terminal SHALL alternar el foco entre ella y el
compositor, de modo que siempre se pueda salir con el teclado. Pegar varias
líneas SHALL pedir confirmación mostrándolas. Un programa NO SHALL poder
escribir en el portapapeles mediante secuencias de escape. Un enlace SHALL
abrirse en el navegador de la persona solo con un gesto explícito. WHERE el
sistema pide movimiento reducido, el cursor NO SHALL parpadear.

#### Scenario: Esc llega al programa

- **WHILE** un editor de texto corre en la terminal
- **WHEN** la persona pulsa Esc
- **THEN** la tecla SHALL llegar al editor
- **AND** el panel SHALL seguir abierto

#### Scenario: Siempre se sale con el teclado

- **WHILE** el foco está en la terminal
- **WHEN** la persona pulsa el acorde de la terminal
- **THEN** el foco SHALL pasar al compositor

#### Scenario: Pegar varias líneas se confirma

- **WHEN** la persona pega un texto de seis líneas
- **THEN** la superficie SHALL mostrarlas y pedir confirmación antes de escribirlas

#### Scenario: Una secuencia de escape no toca el portapapeles

- **WHEN** un programa emite una secuencia para escribir en el portapapeles
- **THEN** el portapapeles de la persona SHALL quedar como estaba
