# agent-harness — delta

Los dos primeros requisitos valen si el mantenedor decide P1 por la salida (a). Con
la salida (b) queda solo el tercero.

## ADDED Requirements

### Requirement: Las skills de una sesión sin perfil se eligen entre las que ya están en disco

WHERE una sesión corre sin perfil de Forge y su agente ofrece un canal oficial para
cargar skills en una sola sesión, la persona SHALL poder añadirle skills que ya
existen en disco: las de la carpeta predeterminada del agente y las de las carpetas
que el usuario nombra en su propia configuración. Un proyecto NO SHALL poder nombrar
carpetas de skills.

El IDE NO SHALL crear, editar, versionar ni guardar skills. La entrega SHALL valer
para esa sesión y SHALL hacerse por el canal oficial del agente; NO SHALL escribirse
nada en la configuración ni en la carpeta del agente. WHERE la sesión lleva un perfil
de Forge, sus skills SHALL ser las del perfil y la sesión NO SHALL añadir ninguna.
Los hooks y los agentes especialistas SHALL seguir llegando solo como parte de un
perfil.

WHEN el agente no anuncia una skill que se le entregó, la sesión SHALL decirlo y NO
SHALL detener el turno.

#### Scenario: Una skill de la carpeta predeterminada se añade a otra configuración

- **WHERE** una configuración con carpeta propia no tiene skills
- **WHEN** arranca una sesión con ella eligiendo una skill de la carpeta predeterminada
- **THEN** el agente SHALL anunciar esa skill en la sesión
- **AND** la carpeta de la configuración NO SHALL contener la skill al terminar

#### Scenario: Con perfil de Forge la sesión no añade skills

- **WHERE** una sesión arranca con un perfil de Forge
- **WHEN** además pide añadir una skill
- **THEN** el arranque SHALL rehusarse diciendo que las skills las fija el perfil

#### Scenario: Un proyecto no nombra carpetas de skills

- **WHERE** la configuración de un proyecto nombra una carpeta de skills
- **WHEN** se listan las skills que se pueden añadir
- **THEN** las de esa carpeta NO SHALL ofrecerse
- **AND** los diagnósticos SHALL decir que esa declaración se ignora

#### Scenario: Un agente sin canal oficial no ofrece elegir

- **WHERE** el agente no ofrece un canal oficial para cargar skills en una sesión
- **WHEN** una sesión pide añadir una skill
- **THEN** el arranque SHALL rehusarse con la razón
- **AND** NO SHALL entregarse la skill por ningún otro camino

#### Scenario: Una skill entregada que el agente no anuncia se dice

- **WHEN** el agente no anuncia una skill que la sesión le entregó
- **THEN** el registro SHALL decir cuál no se cargó
- **AND** el turno SHALL continuar

### Requirement: De una skill en disco se lee su nombre y su descripción

Para listar las skills que hay en disco, Meltemi SHALL leer únicamente los nombres de
las carpetas de skills que el proveedor documenta —declaradas como datos, con la
fecha y la fuente de su verificación— y, de cada una, el nombre y la descripción de
su archivo de skill, acotada. NO SHALL leer ningún otro archivo de la carpeta de un
agente. Una skill que excede los topes de archivos o de tamaño, o que contiene un
enlace que sale de su carpeta, NO SHALL entregarse y SHALL listarse con su razón.

#### Scenario: Listar skills no lee más que su encabezado

- **WHEN** se listan las skills de una carpeta
- **THEN** de cada una SHALL responderse su nombre, su descripción y su origen
- **AND** ningún archivo de la carpeta del agente fuera de las carpetas de skills
  SHALL leerse

#### Scenario: Una carpeta sin verificar no se lista

- **WHERE** el registro no declara dónde documenta su proveedor las skills de un
  agente
- **THEN** NO SHALL listarse ninguna skill para ese agente
- **AND** la respuesta SHALL decir que no hay carpeta verificada

#### Scenario: Una skill que excede los topes no se entrega

- **WHEN** una sesión pide añadir una skill cuya carpeta excede el tope de tamaño
- **THEN** el arranque SHALL rehusarse nombrando la skill y el tope

### Requirement: Las skills que el agente anunció se muestran con su origen

WHEN el agente anuncia las skills que cargó, el daemon SHALL poder responder, por
cada una, de dónde vino —el proyecto, la configuración, la sesión, un perfil de
Forge o el propio agente— hasta donde lo sabe, y NO SHALL atribuir un origen que no
conoce. WHERE el agente no anuncia skills, SHALL decirse en lugar de listar ninguna.

#### Scenario: La skill de un perfil se distingue de la del proyecto

- **WHERE** una sesión con perfil de Forge corre en un proyecto con una skill propia
- **WHEN** se consulta con qué corre la sesión
- **THEN** la skill del perfil SHALL nombrar su perfil y la del proyecto, el proyecto

#### Scenario: Una skill de origen desconocido no recibe uno inventado

- **WHEN** el agente anuncia una skill que Meltemi no entregó ni encontró en disco
- **THEN** SHALL mostrarse como del propio agente

#### Scenario: Un agente que no anuncia skills lo dice

- **WHERE** el agente no anuncia las skills que carga
- **WHEN** se consulta con qué corre la sesión
- **THEN** la respuesta SHALL decir que el agente no informa de sus skills
