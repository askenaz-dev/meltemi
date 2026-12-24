# permission-rules — delta

## ADDED Requirements

### Requirement: Un allow del proyecto rige cuando se acepta en este equipo

Una regla `allow` del archivo de reglas de un proyecto NO SHALL conceder nada hasta
que una persona la acepte en este equipo. Una regla `deny` de ese archivo SHALL
regir sin aceptación. La aceptación SHALL ser de cada regla por su contenido: una
regla que cambia en su efecto, su herramienta, su prefijo de comando, su exactitud
o su prefijo de ruta SHALL tratarse como otra regla, y esperar. Reordenar el
archivo o quitar una regla NO SHALL pedir aceptación.

WHILE una regla espera, la sesión SHALL abrirse y trabajar, y lo que esa regla
concedería SHALL escalar a una persona. Las reglas globales y las de sesión NO
SHALL necesitar aceptación.

#### Scenario: Una regla allow recién clonada no concede
- **WHERE** el archivo de reglas del proyecto permite un comando y nadie lo aceptó en este equipo
- **WHEN** el agente pide ejecutar ese comando en modo autónomo
- **THEN** SHALL escalar a una persona

#### Scenario: Un deny del repositorio rige sin aceptarlo
- **WHERE** el archivo de reglas del proyecto deniega `git push` y nadie aceptó nada
- **WHEN** el agente pide ejecutar `git push origin main`
- **THEN** el daemon SHALL denegar

#### Scenario: Un allow sin aceptar no pisa un deny global
- **WHERE** el usuario deniega un comando para todos sus proyectos y el archivo del proyecto lo permite sin estar aceptado
- **WHEN** el agente pide ese comando
- **THEN** el daemon SHALL denegar

#### Scenario: Una regla que cambia vuelve a esperar
- **WHERE** la persona aceptó la regla que permite `npm test`
- **WHEN** el archivo pasa a permitir todo lo que empiece por `npm` y se abre una sesión
- **THEN** la regla nueva SHALL esperar
- **AND** `npm install` SHALL escalar a una persona

#### Scenario: Reordenar el archivo no pide nada
- **WHEN** las reglas aceptadas cambian de orden en el archivo y se abre una sesión
- **THEN** todas SHALL seguir rigiendo y ninguna SHALL esperar

#### Scenario: Sin aceptar se trabaja igual
- **WHERE** el proyecto trae reglas que nadie aceptó
- **WHEN** la persona abre una sesión y envía una instrucción
- **THEN** la sesión SHALL arrancar y el agente SHALL trabajar
- **AND** la lectura contenida SHALL seguir pasando sin preguntar

### Requirement: La aceptación vive fuera del repositorio y nadie la escribe por la persona

La aceptación SHALL guardarse en la carpeta de configuración del usuario, ligada a
la raíz del proyecto, con cada regla aceptada y su fecha, y NO SHALL escribirse
dentro del repositorio. El daemon NO SHALL conceder por regla ni por modo una
petición que escriba, borre o mueva ese almacén, bajo ninguno de sus nombres. Un
worktree de tarea SHALL usar la aceptación de su proyecto. WHERE el mismo
repositorio se abre desde otra carpeta, sus reglas SHALL esperar de nuevo.

#### Scenario: Nadie se acepta las reglas
- **WHERE** una regla amplia permite escribir en la carpeta de configuración del usuario
- **WHEN** un agente pide escribir el almacén de aceptación en modo autónomo
- **THEN** SHALL escalar a una persona
- **AND** la petición SHALL decir que cambia lo que el agente puede hacer

#### Scenario: La copia en otra carpeta espera por su cuenta
- **WHERE** la persona aceptó las reglas de un proyecto
- **WHEN** abre otra copia del mismo repositorio en otra carpeta
- **THEN** las reglas de esa copia SHALL esperar

#### Scenario: Un worktree de tarea usa la aceptación de su proyecto
- **WHERE** la persona aceptó una regla del proyecto
- **WHEN** una sesión trabaja en un worktree de tarea de ese proyecto
- **THEN** la regla SHALL regir en ella

### Requirement: Se acepta lo que se vio

El daemon SHALL responder, para un proyecto, qué reglas trae su archivo y el estado
de cada una —espera, aceptada o restricción—, cuáles de las aceptadas ya no están
en él, y una huella de las que esperan. SHALL permitir aceptar, dejar y retirar
reglas, y SHALL rehusar una aceptación cuya huella no corresponda a lo que el
archivo trae en ese momento.

Una regla aceptada SHALL regir de inmediato en las sesiones vivas del proyecto y
SHALL resolver las peticiones en espera que casan con ella. Una retirada SHALL
dejar de regir desde la petición siguiente. Aceptar y retirar SHALL quedar en el
registro de cada sesión viva alcanzada, con las reglas y su archivo. Dejar una regla
SHALL recordar que la persona la vio y NO SHALL concederla.

#### Scenario: El archivo que cambió entre mirar y aceptar no se acepta
- **WHEN** el archivo de reglas cambia después de consultarlo y llega la aceptación con la huella anterior
- **THEN** el daemon SHALL rehusar y decir que hay que mirarlo otra vez
- **AND** ninguna regla SHALL quedar aceptada

#### Scenario: Aceptar resuelve lo que esperaba
- **WHILE** una petición espera en una sesión viva del proyecto
- **WHEN** la persona acepta la regla que la concede
- **THEN** la petición SHALL resolverse con procedencia de regla
- **AND** el registro de la sesión SHALL contener la regla aceptada y su archivo

#### Scenario: Retirar devuelve la pregunta
- **WHEN** la persona retira la aceptación de una regla y el agente repite la petición
- **THEN** SHALL escalar a una persona

#### Scenario: Dejar no concede
- **WHEN** la persona deja sin aceptar las reglas que esperan
- **THEN** ninguna SHALL regir
- **AND** el daemon SHALL dejar de contarlas como nuevas

### Requirement: Lo que la persona crea queda aceptado

Una regla de proyecto creada al decidir una petición SHALL quedar aceptada en este
equipo en el mismo paso. WHERE la regla es igual a una que espera, el daemon SHALL
aceptar esa y NO SHALL escribirla otra vez. IF la aceptación no se puede guardar,
la petición SHALL decidirse, la regla SHALL regir en las sesiones vivas y la
respuesta SHALL decir que no quedó aceptada.

#### Scenario: La regla creada al decidir rige en la sesión siguiente
- **WHEN** la persona permite un comando en el proyecto y después abre otra sesión en él
- **THEN** el comando SHALL concederse sin escalar

#### Scenario: Crear una regla igual a una que espera la acepta
- **WHERE** el archivo del proyecto trae una regla que espera
- **WHEN** la persona crea desde una petición una regla igual
- **THEN** el archivo NO SHALL ganar una entrada
- **AND** la regla SHALL quedar aceptada

### Requirement: La petición dice qué regla sin aceptar la habría concedido

WHEN una petición escala a una persona y una regla del proyecto que espera
aceptación la habría concedido, la petición pendiente SHALL llevar esa regla. La
consulta de las reglas que rigen una sesión SHALL responder también las que
esperan, sin confundirlas con las que rigen.

#### Scenario: La cola nombra la regla que espera
- **WHERE** el proyecto trae una regla sin aceptar que permite `npm test`
- **WHEN** el agente pide ejecutar `npm test`
- **THEN** la petición pendiente SHALL llevar esa regla como no aceptada

## MODIFIED Requirements

### Requirement: Persistencia de reglas por ámbito
Las reglas SHALL persistir en TOML: globales en el directorio de configuración
del usuario y de proyecto en `.meltemi/`. El daemon MUST recargarlas al abrir
sesión y validar su forma, reportando reglas malformadas como diagnóstico sin
descartar el resto. Del archivo del proyecto, el daemon SHALL poner en vigor las
reglas `deny` y, de las `allow`, solo las aceptadas en este equipo.

#### Scenario: Regla malformada no derriba el motor
- **WHEN** el archivo de reglas contiene una entrada inválida
- **THEN** el daemon SHALL reportar la entrada con su ubicación
- **AND** SHALL aplicar las reglas válidas restantes

#### Scenario: Al abrir sesión rigen las restricciones y lo aceptado
- **WHERE** el archivo del proyecto trae un `deny`, un `allow` aceptado y un `allow` sin aceptar
- **WHEN** se abre una sesión
- **THEN** SHALL regir el `deny` y el `allow` aceptado
- **AND** el `allow` sin aceptar NO SHALL regir
