# fleet-catalog — delta

## ADDED Requirements

### Requirement: Una configuración declara su acceso

Una configuración SHALL declarar con qué acceso corre su agente: la sesión iniciada
en el CLI oficial, o una clave de API. Sin declaración SHALL regir la sesión
iniciada. El catálogo SHALL exponer el acceso de cada configuración. Las superficies
SHALL nombrar los dos accesos «Cuenta» y «Clave de API», y toda superficie que nombre
una configuración de clave de API SHALL decir con palabras que cobra por uso.

Una entrada del registro SHALL declarar qué accesos admite. Una configuración NO
SHALL poder declarar un acceso que su entrada no admite. Un comando literal y un
perfil declarado por un proyecto SHALL correr siempre con la sesión iniciada.

#### Scenario: Sin declaración el acceso es la sesión iniciada

- **WHEN** el catálogo lista una configuración que no declara acceso
- **THEN** SHALL exponerla como de cuenta

#### Scenario: Una entrada que no admite clave de API no la ofrece

- **WHERE** la entrada del registro de un agente no declara el acceso por clave
- **WHEN** un cliente intenta declarar clave de API en una configuración suya
- **THEN** el daemon SHALL rehusar con la razón
- **AND** la configuración SHALL conservar su acceso anterior

#### Scenario: La configuración de clave se lee como de cobro por uso

- **WHEN** el catálogo lista una configuración que declara clave de API
- **THEN** su fila SHALL exponer ese acceso
- **AND** las superficies SHALL decir que cobra por uso con palabras

### Requirement: La clave de API se nombra y nunca se guarda

Una configuración de clave de API MAY nombrar una variable del entorno del daemon.
Al lanzar una sesión, el daemon SHALL entregar el valor de esa variable al proceso
del agente, en la variable que la entrada del registro declara para la clave del
proveedor. El valor MUST NOT escribirse en archivo, registro, línea de comando ni
respuesta del contrato alguna. El catálogo SHALL exponer el nombre de la variable y
si está definida, y nada más.

El nombre SHALL validarse como nombre de variable y NO SHALL aceptarse un valor con
apariencia de secreto. Un rehúso MUST NOT repetir lo que se escribió. WHEN la
variable nombrada no está definida, la sesión SHALL rehusarse antes de lanzar el
agente, nombrando la variable.

Meltemi NO SHALL pedir, validar ni almacenar una clave, ni comprobar si el CLI
guarda una.

#### Scenario: La variable nombrada llega al agente y a ningún registro

- **WHERE** una configuración de clave nombra una variable definida
- **WHEN** arranca una sesión con ella
- **THEN** el proceso del agente SHALL recibir el valor en la variable del proveedor
- **AND** el valor NO SHALL aparecer en el registro de la sesión, en el del daemon
  ni en archivo alguno que Meltemi escriba

#### Scenario: Una variable sin definir rehúsa antes de lanzar

- **WHERE** una configuración de clave nombra una variable que no está definida
- **WHEN** se arranca una sesión con ella
- **THEN** la sesión SHALL rehusarse antes de lanzar el agente
- **AND** el diagnóstico SHALL nombrar la variable

#### Scenario: Una clave pegada como nombre se rehúsa sin repetirla

- **WHEN** un cliente declara como nombre de variable un valor con apariencia de
  clave
- **THEN** el daemon SHALL rehusar
- **AND** ni el diagnóstico ni registro alguno SHALL contener ese valor

### Requirement: Una configuración de cuenta no hereda la clave del entorno

WHERE una configuración corre con la sesión iniciada y la entrada del registro
declara la variable de clave del proveedor, el daemon SHALL lanzar el agente sin esa
variable, aunque exista en el entorno del daemon.

#### Scenario: La variable de clave del entorno no llega a una sesión de cuenta

- **WHERE** el entorno del daemon define la variable de clave del proveedor
- **WHEN** arranca una sesión con una configuración de cuenta
- **THEN** el proceso del agente NO SHALL recibir esa variable

### Requirement: Valores por defecto de una configuración

Una configuración SHALL poder declarar, además del modelo y el esfuerzo, una
autonomía por defecto, los servidores MCP que no entrega y un perfil de Forge
preferido. Una sesión nueva SHALL empezar con esos valores y lo que la sesión
declare SHALL prevalecer. Una configuración que no declare nada NO SHALL imponer
nada. Los valores de una configuración vinculada SHALL persistir en el almacén del
daemon.

La autonomía por defecto SHALL admitir los modos manual, semi y autónomo. El modo
sin preguntas NO SHALL poder declararse: SHALL rehusarse al escribirlo, y un valor
así hallado en un archivo NO SHALL aplicarse y SHALL diagnosticarse. Una
conversación que continúa SHALL conservar su modo y NO SHALL tomar el de la
configuración.

El perfil de Forge preferido SHALL usarse solo cuando el proyecto lo tiene instalado
y no declara otro por defecto.

#### Scenario: La sesión hereda la autonomía de su configuración

- **WHERE** una configuración declara el modo semi por defecto
- **WHEN** arranca una sesión con ella sin declarar modo
- **THEN** la sesión SHALL correr en modo semi
- **AND** su registro SHALL decir que el modo vino de la configuración

#### Scenario: Lo que la sesión declara pisa el valor de la configuración

- **WHERE** una configuración declara el modo autónomo por defecto
- **WHEN** la sesión declara el modo manual
- **THEN** SHALL regir el manual

#### Scenario: Sin preguntas se rehúsa como valor por defecto

- **WHEN** un cliente declara el modo sin preguntas como autonomía por defecto
- **THEN** el daemon SHALL rehusar nombrando los modos admitidos y la razón
- **AND** la configuración SHALL conservar su valor anterior

#### Scenario: Un modo sin preguntas escrito en un archivo no se aplica

- **WHERE** un archivo de configuración declara el modo sin preguntas por defecto
- **WHEN** arranca una sesión con esa configuración
- **THEN** la sesión SHALL arrancar sin autonomía heredada
- **AND** el diagnóstico SHALL decir por qué

#### Scenario: Los valores de una cuenta vinculada sobreviven a un reinicio

- **WHEN** se declaran modelo, esfuerzo y autonomía en una configuración vinculada y
  el daemon se reinicia
- **THEN** el catálogo SHALL listar los tres valores

#### Scenario: Continuar una conversación no toma la autonomía de la configuración

- **WHERE** una conversación corría en modo manual
- **WHEN** se retoma después de que su configuración declare el modo autónomo
- **THEN** SHALL continuar en modo manual

### Requirement: Lo que cuelga de una configuración se lee solo del ámbito de usuario

El acceso, la variable de clave y los valores por defecto de una configuración SHALL
leerse únicamente del almacén del daemon y de la configuración del usuario. Declarados
en la configuración de un proyecto SHALL ignorarse con un diagnóstico que lo diga.
Un perfil declarado por un proyecto con el nombre de una configuración del usuario
NO SHALL reemplazarla.

#### Scenario: Un proyecto que declara acceso por clave se ignora con diagnóstico

- **WHERE** la configuración de un proyecto declara un perfil con acceso por clave
- **WHEN** se carga la configuración de ese proyecto
- **THEN** ese perfil SHALL quedar como de cuenta
- **AND** los diagnósticos SHALL decir qué campo se ignoró y dónde se declara

#### Scenario: Un perfil de proyecto no reemplaza una configuración del usuario

- **WHERE** un proyecto declara un perfil con el nombre de una configuración del
  usuario y otro entorno
- **WHEN** una sesión de ese proyecto nombra esa configuración
- **THEN** SHALL lanzarse con el entorno de la configuración del usuario
- **AND** los diagnósticos SHALL decir que el perfil del proyecto no rige

### Requirement: La carpeta de una configuración recibe un solo archivo de Meltemi

Como única excepción a la prohibición de leer y listar el directorio de contexto de
una configuración, Meltemi SHALL poder leer y escribir en él el archivo de
instrucciones de usuario que el proveedor documenta, dentro de su bloque gestionado
y con el consentimiento registrado para ese destino. NO SHALL leer, listar ni
escribir ningún otro archivo de esa carpeta, y desvincular NO SHALL borrar el archivo.

#### Scenario: Entregar reglas no toca nada más de la carpeta

- **WHERE** la carpeta de una configuración contiene archivos del CLI
- **WHEN** se entregan las reglas de esa configuración
- **THEN** el único archivo que cambia SHALL ser el de instrucciones
- **AND** ningún otro archivo SHALL leerse ni listarse
