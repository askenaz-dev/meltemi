# fleet-catalog — delta

## ADDED Requirements

### Requirement: Un solo nombre en pantalla para lo que cuelga de un agente

Toda superficie SHALL nombrar el perfil de lanzamiento con una sola palabra:
«configuración» en español y «configuration» en inglés. NO SHALL nombrarlo
«suscripción», «perfil», «cuenta» ni «vínculo». «Cuenta» SHALL quedar para el tipo
de acceso de una configuración, y los nombres de otras cosas —la cuenta Meltemi, el
perfil de Forge— SHALL conservarse. Los identificadores del contrato NO SHALL
cambiar por esto.

#### Scenario: Ningún mensaje nombra el nodo con otra palabra

- **WHEN** se leen los catálogos de mensajes del escritorio, del compañero y del
  terminal
- **THEN** ninguno SHALL nombrar un perfil de lanzamiento como suscripción, perfil,
  cuenta o vínculo
- **AND** «Cuenta Meltemi» y «Perfil de Forge» SHALL seguir nombrando lo suyo

#### Scenario: El contrato conserva sus nombres

- **WHEN** un cliente anterior invoca `subscription/link` y lee `fleet/list`
- **THEN** los métodos y los campos SHALL responder con los nombres de siempre

### Requirement: Una configuración tiene un nombre libre y un identificador derivado

Vincular SHALL aceptar un nombre libre de 1 a 60 caracteres, sin caracteres de
control, y SHALL derivar de él el identificador cuando el cliente no lo indica:
minúsculas, letras latinas sin su signo diacrítico, cualquier otro carácter
convertido en guion, sin guiones repetidos ni en los extremos, y como mucho 40
caracteres. WHERE la derivación queda vacía SHALL usar `config`. WHERE el
identificador coincide con un agente del catálogo, con otro perfil o con un nombre
de dispositivo reservado de Windows, SHALL añadirle un sufijo numérico. Dos perfiles
del mismo agente NO SHALL compartir nombre, sin distinguir mayúsculas.

El nombre SHALL persistir en el perfil y `fleet/list` SHALL devolverlo como nombre
visible. Un perfil sin nombre declarado SHALL mostrarse con su identificador. Un
cliente que indica solo el identificador SHALL seguir creando el vínculo.

#### Scenario: Un nombre con mayúsculas y espacios se acepta

- **WHEN** se vincula con el nombre «Cuenta del trabajo»
- **THEN** el perfil SHALL crearse con el identificador `cuenta-del-trabajo`
- **AND** `fleet/list` SHALL devolver «Cuenta del trabajo» como nombre visible

#### Scenario: Las letras con signo lo pierden en el identificador

- **WHEN** se vincula con el nombre «Ñandú 2»
- **THEN** el identificador SHALL ser `nandu-2`

#### Scenario: Un nombre sin letras latinas recibe un identificador

- **WHEN** se vincula con un nombre del que no queda ninguna letra ni cifra
- **THEN** el identificador SHALL ser `config`, con sufijo si está ocupado

#### Scenario: Un identificador ocupado recibe un sufijo

- **WHERE** ya existe un perfil `trabajo`
- **WHEN** se vincula otro agente con el nombre «Trabajo»
- **THEN** el identificador SHALL ser `trabajo-2`

#### Scenario: Un nombre reservado por Windows no nombra una carpeta

- **WHEN** se vincula con el nombre «con»
- **THEN** el identificador NO SHALL ser `con`
- **AND** el directorio de contexto SHALL crearse con el identificador devuelto

#### Scenario: Dos configuraciones del mismo agente no comparten nombre

- **WHERE** un agente ya tiene un perfil llamado «Trabajo»
- **WHEN** se vincula otro del mismo agente con el nombre «trabajo»
- **THEN** el daemon SHALL rehusar
- **AND** NO SHALL crear directorio ni perfil

#### Scenario: Un nombre con comillas sobrevive al almacén

- **WHEN** se vincula con un nombre que lleva comillas y una barra inversa
- **THEN** el nombre que `fleet/list` devuelve tras recargar la configuración SHALL
  ser el mismo, carácter a carácter

#### Scenario: Un cliente anterior sigue vinculando con el identificador

- **WHEN** un cliente vincula indicando solo un identificador válido
- **THEN** el perfil SHALL crearse con ese identificador
- **AND** su nombre visible SHALL ser el identificador

### Requirement: El identificador se consulta sin crear nada

`subscription/link` SHALL aceptar una consulta sin efecto que devuelve el
identificador que usaría y si reutilizaría un directorio de contexto que quedó de un
vínculo anterior. La consulta SHALL aplicar las mismas reglas y los mismos rehúsos
que la creación, y NO SHALL crear directorio ni perfil.

#### Scenario: La consulta no deja rastro

- **WHEN** un cliente consulta el identificador de un nombre
- **THEN** la respuesta SHALL traer el identificador que la creación usaría
- **AND** NO SHALL existir después ningún directorio ni perfil nuevo

#### Scenario: La consulta avisa de una carpeta que se reutiliza

- **WHERE** queda el directorio de contexto de un vínculo que se deshizo
- **WHEN** un cliente consulta un nombre que da ese mismo identificador
- **THEN** la respuesta SHALL decir que ese directorio se reutilizaría

### Requirement: Renombrar una configuración no mueve nada

El daemon SHALL ofrecer `subscription/rename`, que cambia el nombre visible de un
perfil del archivo gestionado. NO SHALL cambiar su identificador ni tocar su
directorio de contexto, y SHALL aplicar al nombre nuevo las reglas del nombre libre.
Un perfil que no está en el archivo gestionado MUST rehusarse con remedio.

#### Scenario: Renombrar conserva el identificador y la carpeta

- **WHEN** se renombra el perfil `trabajo` a «Cliente A»
- **THEN** `fleet/list` SHALL devolver «Cliente A» con el identificador `trabajo`
- **AND** el directorio de contexto SHALL seguir en su ruta, sin cambios

#### Scenario: Una escrita a mano no se renombra desde una superficie

- **WHEN** se renombra un perfil que vive en el `config.toml` del usuario
- **THEN** el daemon MUST rehusar con un remedio que nombra ese archivo

### Requirement: El rehúso de un vínculo dice su motivo como dato

Todo rehúso de vincular, renombrar o desvincular SHALL llevar, además del detalle y
el remedio en prosa, un motivo estable y legible por máquina y, cuando el motivo es
de un campo, cuál: el nombre, el identificador o la variable. Las superficies SHALL
poder decirlo en su idioma sin interpretar la prosa.

#### Scenario: El nombre vacío nombra su campo

- **WHEN** se vincula con un nombre en blanco
- **THEN** el error SHALL llevar el motivo de nombre vacío y el campo del nombre

#### Scenario: La prosa se conserva para quien no conoce el motivo

- **WHEN** un cliente anterior recibe un rehúso
- **THEN** el detalle y el remedio en prosa SHALL seguir presentes

### Requirement: El catálogo dice de dónde viene cada configuración

`fleet/list` SHALL declarar, en cada fila de perfil, su origen: el archivo
gestionado por el daemon, el `config.toml` del usuario o la configuración de un
proyecto. Solo los del archivo gestionado SHALL poder renombrarse y desvincularse
desde una superficie.

#### Scenario: Una creada desde Meltemi se declara gestionada

- **WHEN** un cliente consulta el catálogo tras vincular
- **THEN** la fila nueva SHALL declarar que vive en el archivo gestionado

#### Scenario: La que declara un proyecto no se confunde con la del usuario

- **WHERE** el proyecto consultado declara un perfil en su configuración
- **THEN** su fila SHALL declarar que viene del proyecto

### Requirement: Una sesión lleva el nombre de su configuración

`session/list` SHALL incluir, en cada sesión que corrió con un perfil, el nombre
visible que ese perfil tiene al listar. WHERE el perfil ya no existe, el campo SHALL
omitirse y el identificador SHALL seguir presente.

#### Scenario: La lista trae el nombre vigente

- **WHERE** una sesión corrió con el perfil `trabajo`, hoy llamado «Cliente A»
- **WHEN** un cliente lista las sesiones
- **THEN** esa sesión SHALL traer «Cliente A» junto a `trabajo`

#### Scenario: Una configuración que ya no existe deja el identificador

- **WHERE** el perfil de una sesión se desvinculó
- **THEN** la sesión SHALL traer su identificador y NO SHALL traer nombre

## MODIFIED Requirements

### Requirement: El vínculo de suscripción de primera clase

El daemon SHALL vincular suscripciones con nombre propio sobre agentes del
catálogo cuya entrada declara su variable de contexto de autenticación, o para los
que el cliente indica la variable que el proveedor documenta: vincular SHALL crear
un perfil de lanzamiento persistido en un archivo gestionado por el daemon, cargado
antes que la configuración manual, de modo que un perfil homónimo escrito a mano
SHALL ganar por la fusión por nombre vigente. Desvincular SHALL retirar únicamente
perfiles del archivo gestionado y MUST rehusar con remedio cuando el perfil vive en
configuración manual. El identificador del vínculo, indicado por el cliente o
derivado de su nombre, MUST ser un componente seguro de ruta antes de nombrar un
directorio. Una variable indicada por el cliente MUST tener forma de variable de
entorno y NO SHALL ser una de las de Meltemi.

#### Scenario: Vincular crea el perfil y la sesión lo honra

- **WHEN** un cliente vincula una suscripción con nombre sobre un agente con
  variable declarada
- **THEN** el catálogo SHALL listar el perfil nuevo como fila propia
- **AND** una sesión que nombra ese perfil SHALL resolver al binario del
  agente subyacente con el contexto del vínculo

#### Scenario: Lo escrito a mano gana y no se desvincula por superficie

- **WHILE** existe un perfil manual con el mismo nombre que un vínculo
- **THEN** la resolución SHALL honrar el perfil manual
- **AND** desvincular ese nombre MUST rehusar con un remedio que apunta a la
  configuración manual

#### Scenario: Vincular sin variable declarada ni indicada rehúsa

- **IF** la entrada del catálogo no declara variable de contexto y el cliente no
  indica ninguna
- **WHEN** un cliente intenta vincular una suscripción sobre ella
- **THEN** el daemon SHALL rehusar con diagnóstico
- **AND** el remedio SHALL nombrar la variable que falta y la vía manual documentada

#### Scenario: La variable que indica el cliente fija el contexto

- **IF** la entrada del catálogo no declara variable de contexto
- **WHEN** un cliente vincula indicando una variable con forma válida
- **THEN** el perfil SHALL fijar esa variable al directorio de contexto del vínculo

#### Scenario: La ruta de contexto no es un secreto

- **WHEN** la configuración carga un perfil cuyo valor de contexto es una
  ruta absoluta con separadores
- **THEN** la higiene MUST NOT rehusarlo como secreto en claro
- **AND** el perfil SHALL resolver en las tres plataformas

#### Scenario: El identificador inválido como ruta rehúsa

- **WHEN** un cliente vincula indicando un identificador que no es componente
  seguro de ruta
- **THEN** el daemon MUST rehusar antes de crear directorio o perfil alguno

### Requirement: Vista Flota poblada

La vista Flota de la TUI SHALL materializar el catálogo como un árbol en texto, con
la línea base de accesibilidad. Cada agente instalado SHALL mostrar su estado como
glifo más palabra, su nivel de integración como etiqueta textual y el marcador del
agente del proyecto; debajo SHALL mostrar sus configuraciones, empezando por la
predeterminada, cada una con su nombre, su identificador cuando difiere y una rama
dibujada que tiene gemelo ASCII. Los agentes sin instalar SHALL reunirse en una
línea con su cuenta y sus nombres, que una tecla anunciada en el pie despliega;
desplegada, cada uno SHALL mostrar su estado y su remedio. Con cero agentes
instalados, la vista MUST mostrar ese grupo desplegado y conservar la pista de
remediación BYO-agent.

#### Scenario: Las configuraciones se leen bajo su agente

- **WHEN** el usuario abre la vista Flota con un agente instalado que tiene dos
  configuraciones
- **THEN** la vista SHALL listar el agente con glifo, palabra y nivel
- **AND** SHALL listar debajo la predeterminada y las dos, con su rama

#### Scenario: Lo no instalado ocupa una línea hasta que se despliega

- **WHEN** hay agentes instalados y otros que no lo están
- **THEN** los no instalados SHALL ocupar una línea con su cuenta
- **AND** la tecla del pie SHALL desplegarlos con su estado y su remedio

#### Scenario: Cero detectados sigue enseñando el camino

- **WHEN** ninguna entrada del catálogo está detectada
- **THEN** la vista SHALL mostrar las entradas como no instaladas, desplegadas, junto
  a la pista BYO-agent
- **AND** SHALL NOT presentar una pantalla muda

#### Scenario: El árbol se lee sin Unicode

- **WHEN** el shell corre bajo presentación ASCII
- **THEN** las ramas SHALL dibujarse con su gemelo ASCII
- **AND** cada configuración SHALL seguir leyéndose bajo su agente
