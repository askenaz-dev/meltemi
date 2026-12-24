# gui-shell — delta

## MODIFIED Requirements

### Requirement: La flota se lee por agente y por suscripción

La vista Flota SHALL presentar cada agente instalado del catálogo como un nodo,
seguido de sus configuraciones: primero la predeterminada, que es la carpeta que el
CLI usa cuando no se le indica otra, y después las demás por nombre. Cada agente
SHALL declarar cuántas configuraciones tiene, y un agente instalado SHALL nacer
desplegado. El nombre accesible de cada configuración SHALL declarar **como texto**
de qué agente lo es. Una configuración cuyo agente subyacente no esté en el catálogo
NO SHALL desaparecer del listado: SHALL mostrarse en un grupo propio, con el
identificador que declara. Lo que la persona pliega SHALL conservarse entre
arranques.

#### Scenario: Varias configuraciones del mismo agente se leen juntas

- **WHEN** un agente del catálogo tiene varias configuraciones
- **THEN** SHALL presentarse seguido de todas ellas
- **AND** el agente SHALL declarar cuántas tiene

#### Scenario: La predeterminada va primero y no se quita

- **WHEN** se despliega un agente instalado
- **THEN** su primera configuración SHALL ser la predeterminada
- **AND** su panel NO SHALL ofrecer renombrarla ni quitarla

#### Scenario: La configuración sin agente conocido no desaparece

- **WHEN** una configuración declara un agente que no está en el catálogo
- **THEN** SHALL listarse en un grupo propio
- **AND** SHALL mostrar el identificador que declara

#### Scenario: La relación no depende de la sangría

- **WHEN** una fila de configuración se lee por su nombre accesible
- **THEN** el agente al que pertenece SHALL estar en él
- **AND** NO SHALL depender de su posición ni de su sangría

#### Scenario: Lo plegado se recuerda

- **WHEN** la persona pliega un agente y vuelve a abrir la aplicación
- **THEN** ese agente SHALL seguir plegado

### Requirement: Vincular suscripciones desde la Flota

El nodo de un agente instalado SHALL ofrecer añadir una configuración. El formulario
SHALL pedir un nombre libre y, WHERE la entrada no declara su variable de contexto,
la variable que el proveedor documenta. SHALL mostrar el identificador que el daemon
derivará antes de crear, y SHALL decir cuándo se reutiliza una carpeta anterior. El
control de enviar NO SHALL nacer desactivado. Un rehúso SHALL mostrarse junto al
campo al que se refiere, en el idioma de la interfaz y enlazado con él para los
lectores de pantalla, y SHALL conservar lo escrito.

Al crearse, la superficie SHALL decir cómo se inicia sesión en ella, con el comando
compuesto a un gesto de copiar. Una configuración creada desde Meltemi SHALL poder
renombrarse y quitarse desde su panel; quitar SHALL pedir confirmación y SHALL decir
que la carpeta de autenticación no se borra. Una configuración que no creó Meltemi
NO SHALL ofrecer esas acciones y SHALL nombrar el archivo donde se cambia.

#### Scenario: Añadir desde el nodo del agente

- **WHEN** el usuario añade una configuración desde el nodo de un agente con
  variable declarada
- **THEN** la Flota SHALL listar la fila nueva bajo ese agente sin recargar la
  aplicación
- **AND** el formulario SHALL haber pedido solo el nombre

#### Scenario: El identificador se ve antes de crear

- **WHEN** el usuario escribe «Cuenta del trabajo» en el nombre
- **THEN** el formulario SHALL mostrar `cuenta-del-trabajo` como identificador
- **AND** NO SHALL haberse creado nada todavía

#### Scenario: El rehúso aparece junto a su campo y en el idioma de la interfaz

- **WHEN** el daemon rehúsa por un nombre ya usado en ese agente
- **THEN** el motivo SHALL leerse junto al campo del nombre, en el idioma de la
  interfaz
- **AND** el campo SHALL conservar lo escrito y quedar marcado como inválido

#### Scenario: Enviar sin nombre dice qué falta

- **WHEN** el usuario pulsa crear con el nombre vacío
- **THEN** el control SHALL haber estado disponible
- **AND** el formulario SHALL decir junto al campo que falta el nombre

#### Scenario: El comando de inicio de sesión queda a un gesto de copiar

- **WHEN** la configuración se crea
- **THEN** su panel SHALL mostrar el comando de autenticación compuesto
- **AND** SHALL ofrecer copiarlo con la acción de copia existente

#### Scenario: La entrada sin variable la pide en el formulario

- **WHEN** el formulario se abre sobre una entrada sin variable de contexto
  declarada
- **THEN** SHALL pedir también la variable que el proveedor documenta
- **AND** SHALL decir para qué sirve

#### Scenario: Quitar dice lo que no borra

- **WHEN** el usuario quita una configuración desde su panel
- **THEN** la superficie SHALL pedir confirmación y declarar que el directorio de
  contexto queda intacto
- **AND** al confirmar, la fila SHALL desaparecer de la Flota

#### Scenario: Una escrita a mano señala su archivo

- **WHEN** se abre el panel de una configuración que no creó Meltemi
- **THEN** NO SHALL ofrecer renombrarla ni quitarla
- **AND** SHALL nombrar el archivo donde se cambia

### Requirement: Panel de detalle sin perder la lista

Seleccionar una fila (agente o configuración de la Flota, sesión) SHALL abrir un
panel de detalle lateral con la información completa y las acciones aplicables (usar
en este proyecto, correr conformidad; cancelar, dirigir), manteniendo la lista
visible y navegable; Esc SHALL cerrar el panel antes de actuar sobre la vista.

#### Scenario: Drawer de agente con acciones

- **WHEN** el usuario selecciona un agente detectado en la Flota
- **THEN** el panel SHALL mostrar su nivel (declarado vs verificado) y sus acciones
- **AND** SHALL ofrecer el binario y el soporte de MCP en su detalle técnico

#### Scenario: Esc cierra el panel primero

- **WHEN** el usuario pulsa Esc con el panel de detalle abierto
- **THEN** SHALL cerrarse el panel y la vista SHALL permanecer

## ADDED Requirements

### Requirement: El árbol de la flota se recorre con el teclado

La Flota SHALL exponerse como una rejilla en árbol con una sola parada de
tabulador. Las flechas arriba y abajo SHALL mover el foco entre las filas visibles;
la derecha SHALL desplegar una fila plegada o bajar a su primera hija; la izquierda
SHALL plegar una fila desplegada o subir a su madre; Inicio y Fin SHALL llevar a la
primera y a la última fila visible; Intro SHALL abrir el panel de la fila; y Tab
SHALL recorrer los controles de la fila antes de salir del árbol. Cada fila SHALL
anunciar su nivel, su posición entre sus hermanas y, si tiene hijas, si está
desplegada. El foco SHALL verse en la fila.

#### Scenario: La derecha despliega y luego baja

- **WHILE** el foco está en un agente plegado
- **WHEN** el usuario pulsa la flecha derecha dos veces
- **THEN** la primera SHALL desplegarlo
- **AND** la segunda SHALL llevar el foco a su primera configuración

#### Scenario: La izquierda sube a la madre

- **WHILE** el foco está en una configuración
- **WHEN** el usuario pulsa la flecha izquierda
- **THEN** el foco SHALL ir a su agente

#### Scenario: Inicio y Fin llevan a los extremos

- **WHEN** el usuario pulsa Fin
- **THEN** el foco SHALL ir a la última fila visible, sin desplegar nada

#### Scenario: El nivel se anuncia

- **WHEN** un lector de pantalla llega a una configuración
- **THEN** SHALL poder anunciar que es de nivel 2 y su posición entre sus hermanas

#### Scenario: Tab no recorre todas las filas

- **WHEN** el usuario entra al árbol con Tab y vuelve a pulsarlo en una fila sin más
  controles
- **THEN** el foco SHALL salir del árbol

### Requirement: Lo no instalado se reúne en un grupo plegado

Los agentes cuyo CLI oficial o único binario no está en el equipo SHALL reunirse al
final en un grupo que declara cuántos son y nace plegado. Un agente con una
instalación a medias que la persona puede arreglar SHALL quedar fuera del grupo, con
su estado y su remedio. WHERE no hay ningún agente instalado, el grupo SHALL nacer
desplegado.

#### Scenario: Ocho sin instalar ocupan una fila

- **WHEN** el catálogo trae ocho agentes sin instalar y dos instalados
- **THEN** la Flota SHALL mostrar los dos instalados y una fila de grupo con el
  número ocho

#### Scenario: Al que le falta el adaptador no se le esconde

- **WHEN** un agente tiene su CLI oficial y le falta el adaptador
- **THEN** SHALL listarse fuera del grupo, con su estado y la acción que lleva al
  remedio

#### Scenario: Sin ninguno instalado el grupo se ve abierto

- **WHEN** ningún agente está instalado
- **THEN** el grupo SHALL mostrarse desplegado
- **AND** la vista SHALL ofrecer el control que reejecuta la detección

### Requirement: Las capas de un agente se leen como detalle técnico

El panel de un agente SHALL decir en una frase cómo lo maneja Meltemi y SHALL
listar sus capas con glifo y palabra. Las rutas, el origen, el identificador y el
soporte de MCP SHALL ofrecerse en una sección de detalle técnico que nace plegada.
Una ruta SHALL mostrarse completa, SHALL cortarse solo después de un separador y
SHALL poder copiarse. El remedio de una capa ausente y la nota legal NO SHALL quedar
dentro de la sección plegada.

#### Scenario: Una ruta larga no se parte dentro de un nombre

- **WHEN** el detalle técnico muestra una ruta más ancha que el panel
- **THEN** cada salto de línea SHALL caer después de un separador de ruta
- **AND** la ruta SHALL leerse completa

#### Scenario: El remedio no se pliega

- **WHEN** se abre el panel de un agente al que le falta una capa
- **THEN** el remedio y su comando SHALL verse sin desplegar nada

#### Scenario: La frase distingue el adaptador propio del ACP nativo

- **WHEN** se abren los paneles de un agente con adaptador de Meltemi y de otro de
  una sola capa
- **THEN** cada uno SHALL decir con sus palabras cómo se maneja

### Requirement: El panel de una configuración dice qué tiene y qué hereda

El panel de una configuración SHALL presentar, en este orden, su acceso, su harness
y sus valores por defecto, y un detalle técnico plegado con su identificador, su
variable y su origen. Una sección sin contenido propio SHALL decir de dónde hereda.

#### Scenario: Una configuración recién creada dice qué hereda

- **WHEN** se abre el panel de una configuración recién creada
- **THEN** la sección del harness SHALL decir que usa el de su agente
- **AND** la de valores por defecto SHALL decir que no tiene propios

### Requirement: Un agente con solo la predeterminada invita a añadir otra

WHERE un agente instalado no tiene más configuración que la predeterminada, su nodo
SHALL terminar con una fila que dice para qué sirve otra y ofrece añadirla como
control enfocable.

#### Scenario: La invitación es una fila con su acción

- **WHEN** se despliega un agente instalado sin configuraciones propias
- **THEN** bajo la predeterminada SHALL verse la invitación con su control

### Requirement: La configuración se nombra igual en toda vista

El compositor de una sesión nueva, la lista de sesiones, el consumo y la carrera
SHALL nombrar la configuración de una sesión por su nombre visible, junto a su
agente. WHERE la configuración ya no existe SHALL mostrar su identificador.

#### Scenario: El compositor ofrece las configuraciones por su nombre

- **WHEN** el usuario despliega la elección de agente en el compositor
- **THEN** cada configuración SHALL ofrecerse por su nombre junto a su agente

#### Scenario: Renombrar se ve en las sesiones que ya corrieron

- **WHEN** se renombra una configuración con sesiones anteriores
- **THEN** la lista de sesiones SHALL mostrar el nombre nuevo
