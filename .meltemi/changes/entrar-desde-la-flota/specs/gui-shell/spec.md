# gui-shell — delta

## ADDED Requirements

### Requirement: Iniciar sesión en una configuración desde la Flota

La fila y el panel de una configuración de tipo cuenta SHALL ofrecer iniciar sesión,
y SHALL ofrecerlo también en ventana privada. Activarlo SHALL abrir una terminal de
la persona con el inicio de sesión del CLI oficial para esa configuración; la
superficie NO SHALL mostrar ni capturar lo que el CLI escribe. Mientras tanto, la
fila SHALL decir que el inicio de sesión está abierto en una terminal. WHERE no se
puede abrir una terminal, SHALL mostrar el comando con su acción de copiar. El
formulario de una configuración nueva SHALL ofrecer crearla e iniciar sesión en un
gesto, y también crearla sin más. WHERE el daemon rehúsa componer el inicio de
sesión, la superficie SHALL decir el motivo en su idioma y NO SHALL ofrecer el botón.

#### Scenario: El botón abre la terminal y no copia nada

- **WHEN** el usuario activa iniciar sesión en una configuración
- **THEN** SHALL abrirse una terminal con el inicio de sesión del CLI oficial
- **AND** la fila SHALL decir que está abierto en una terminal

#### Scenario: Crear e iniciar sesión es un gesto

- **WHEN** el usuario elige crear e iniciar sesión en el formulario
- **THEN** la configuración SHALL crearse
- **AND** SHALL abrirse la terminal con su inicio de sesión, sin otro gesto

#### Scenario: Sin terminal conocida queda el comando

- **WHERE** la superficie no encuentra una terminal que abrir
- **WHEN** el usuario activa iniciar sesión
- **THEN** SHALL mostrarse el comando con su acción de copiar

#### Scenario: Una configuración de un proyecto no ofrece iniciar sesión

- **WHEN** se abre el panel de una configuración que declara el proyecto
- **THEN** NO SHALL ofrecer iniciar sesión
- **AND** SHALL decir que su carpeta la eligió el repositorio

#### Scenario: Un agente sin gesto declarado lo dice

- **WHEN** se abre el panel de una configuración cuyo agente no declara cómo se
  inicia sesión
- **THEN** SHALL decir que se hace con su CLI
- **AND** NO SHALL ofrecer el botón

### Requirement: El estado de acceso se ve con forma y palabra

Cada configuración cuyo agente declara verbo de estado SHALL mostrar si tiene la
sesión iniciada, si falta iniciarla o si no se ha comprobado, con glifo y palabra, y
en su panel SHALL decir cuándo se comprobó y que lo dice el propio CLI. La
superficie SHALL pedir el estado al abrir la Flota cuando la última respuesta es
antigua, al volver el foco tras un inicio de sesión y por un control de comprobar.
NO SHALL pedirlo por temporizador. Una configuración cuyo agente no declara verbo de
estado NO SHALL mostrar estado.

#### Scenario: Tras iniciar sesión la fila cambia sola

- **WHILE** hay un inicio de sesión abierto desde la Flota
- **WHEN** la ventana de Meltemi recupera el foco
- **THEN** la superficie SHALL pedir el estado de esa configuración
- **AND** la fila SHALL mostrar el nuevo estado sin recargar la vista

#### Scenario: El estado no depende del color

- **WHEN** una configuración tiene la sesión sin iniciar
- **THEN** la fila SHALL decirlo con un glifo y con palabras

#### Scenario: Sin verbo de estado no se pinta nada

- **WHEN** el agente de una configuración no declara verbo de estado
- **THEN** su fila NO SHALL mostrar un estado de acceso

#### Scenario: Con la Flota abierta nada se pregunta solo

- **WHILE** la Flota permanece abierta sin gestos de la persona
- **THEN** la superficie NO SHALL pedir el estado

### Requirement: La ventana privada dice lo que hace

WHERE el CLI no deja elegir navegador, iniciar sesión en ventana privada SHALL abrir
una ventana privada vacía y SHALL decir que el enlace se copia de la terminal y se
pega en ella. WHERE Meltemi no sabe abrir una ventana privada del navegador de la
persona, SHALL decirlo y SHALL llevar al ajuste donde se escribe el comando. Las
plantillas del navegador privado y de la terminal SHALL ser de ámbito usuario y NO
SHALL leerse de un proyecto.

#### Scenario: El plan B avisa de que hay que pegar

- **WHERE** el registro no declara variable de navegador para la plataforma
- **WHEN** el usuario inicia sesión en ventana privada
- **THEN** la superficie SHALL decir que el enlace se copia de la terminal
- **AND** SHALL abrir una ventana privada vacía

#### Scenario: Un navegador desconocido lleva a Ajustes

- **WHERE** no hay plantilla de navegador privado ni un navegador reconocido
- **WHEN** el usuario elige la ventana privada
- **THEN** la superficie SHALL decir que no sabe abrirla
- **AND** SHALL ofrecer ir al ajuste donde se escribe el comando

#### Scenario: Un proyecto no fija la terminal ni el navegador

- **WHERE** la configuración de un proyecto declara una plantilla de terminal
- **WHEN** se inicia sesión desde la Flota
- **THEN** la superficie SHALL usar la del usuario o la de la plataforma

### Requirement: En otro equipo se muestra el comando

WHERE la superficie llega al daemon de otro equipo, NO SHALL lanzar ningún inicio de
sesión: SHALL mostrar la línea que se ejecuta allí, con su acción de copiar, y SHALL
seguir ofreciendo comprobar el estado.

#### Scenario: La flota de otro equipo no abre una terminal aquí

- **WHERE** la superficie llega al daemon por un comando hacia otro equipo
- **WHEN** el usuario abre el acceso de una configuración
- **THEN** SHALL ver la línea para ejecutar allí y la acción de copiar
- **AND** ningún proceso del CLI oficial SHALL lanzarse en este equipo
