# gui-shell — delta

## ADDED Requirements

### Requirement: El nodo de una configuración muestra lo que cuelga de ella

El detalle de una configuración en la Flota SHALL mostrar, en este orden, su acceso,
su carpeta, su harness y sus valores por defecto. El harness SHALL listar las reglas
que rigen con el ámbito de cada una, lo pisado y lo inválido plegados, y el estado
del destino donde se entregan. WHERE falta el consentimiento, SHALL nombrar el
archivo y ofrecer escribirlo; la escritura SHALL ocurrir solo tras ese gesto.

WHERE la configuración tiene carpeta propia, el detalle SHALL decir que no ve los
ajustes, las skills ni las instrucciones de la carpeta predeterminada. Una
configuración escrita a mano SHALL mostrarse sin controles de edición y SHALL decir
en qué archivo se edita.

#### Scenario: El detalle dice dónde se escribieron las reglas

- **WHERE** las reglas de una configuración están entregadas
- **WHEN** se abre su detalle
- **THEN** SHALL verse la ruta del archivo de instrucciones
- **AND** cada regla SHALL verse con su ámbito de origen

#### Scenario: Sin permiso el detalle ofrece escribir nombrando el archivo

- **WHERE** el destino de una configuración no tiene consentimiento
- **WHEN** se abre su detalle
- **THEN** SHALL decir que las reglas no llegan a esa configuración y nombrar el archivo
- **AND** el archivo SHALL escribirse solo cuando la persona lo permite

#### Scenario: Una carpeta propia dice lo que no ve

- **WHEN** se abre el detalle de una configuración con carpeta propia
- **THEN** SHALL decir que no ve los ajustes, las skills ni las instrucciones de la
  carpeta predeterminada

#### Scenario: Una configuración escrita a mano se lee y no se edita

- **WHEN** se abre el detalle de una configuración declarada en el archivo del usuario
- **THEN** sus valores SHALL verse sin controles de edición
- **AND** SHALL nombrarse el archivo donde se edita

### Requirement: Una configuración de clave dice que cobra por uso donde se nombra

Toda vista del escritorio que nombre una configuración de clave de API —su fila en
la Flota, su detalle, la ficha del compositor y la sesión— SHALL decir con palabras
que cobra por uso. NO SHALL decirlo solo con color o con un glifo. El compositor
SHALL decirlo antes de enviar la primera instrucción.

#### Scenario: La fila de la flota dice cobra por uso con palabras

- **WHEN** la Flota lista una configuración de clave de API
- **THEN** su fila SHALL contener las palabras que dicen que cobra por uso

#### Scenario: El compositor avisa del cobro antes de enviar

- **WHEN** la persona elige una configuración de clave de API en el compositor
- **THEN** el compositor SHALL decir que la sesión cobra por uso y a qué configuración
- **AND** SHALL decirlo antes de que se envíe la instrucción

### Requirement: El acceso se declara sin escribir la clave

El formulario de una configuración SHALL ofrecer el acceso por cuenta y, donde
el agente lo admite, por clave de API, y SHALL decir en cada opción quién paga y
cómo. Para la clave SHALL ofrecer que la guarde el CLI o nombrar una variable de
entorno. NO SHALL existir campo alguno donde escribir la clave. Un valor con
apariencia de clave en el campo del nombre SHALL rechazarse junto al campo, sin
enviarse al daemon y sin repetirse en mensaje alguno. Guardar una configuración de
clave SHALL nombrar el cobro en el propio botón.

#### Scenario: El campo pide el nombre de la variable

- **WHEN** la persona elige la variable de entorno como fuente de la clave
- **THEN** el campo SHALL pedir un nombre de variable
- **AND** su ayuda SHALL decir que se escribe el nombre y no la clave

#### Scenario: Una clave pegada se rechaza junto al campo

- **WHEN** la persona pega un valor con apariencia de clave en el campo del nombre
- **THEN** el error SHALL mostrarse junto al campo
- **AND** el valor NO SHALL enviarse ni aparecer en mensaje alguno

#### Scenario: La variable sin definir se dice en el detalle

- **WHERE** una configuración nombra una variable que no está definida
- **WHEN** se abre su detalle
- **THEN** SHALL decir que no está definida en el entorno de Meltemi y cómo remediarlo

### Requirement: El compositor muestra lo que la sesión hereda

Al elegir una configuración, el compositor de una sesión nueva SHALL mostrar en sus
fichas los valores por defecto de esa configuración —modelo, esfuerzo, autonomía y
perfil de Forge— y SHALL decir de qué configuración vienen. Cambiar de configuración
SHALL actualizar lo heredado y SHALL conservar lo que la persona eligió a mano
mientras siga siendo válido. El modo sin preguntas NO SHALL ofrecerse entre los
valores por defecto de una configuración, y la superficie SHALL decir por qué.

#### Scenario: Elegir una configuración trae sus valores con su origen

- **WHERE** una configuración declara modelo y autonomía por defecto
- **WHEN** la persona la elige en el compositor
- **THEN** las fichas SHALL mostrar esos valores
- **AND** SHALL decir que vienen de esa configuración

#### Scenario: Lo elegido a mano sobrevive a cambiar de configuración

- **WHERE** la persona eligió una autonomía a mano
- **WHEN** cambia de configuración
- **THEN** la autonomía elegida SHALL conservarse
- **AND** las fichas que no tocó SHALL tomar los valores de la configuración nueva

#### Scenario: Sin preguntas no está entre los valores por defecto

- **WHEN** se abre la autonomía por defecto de una configuración
- **THEN** el modo sin preguntas NO SHALL ofrecerse
- **AND** la superficie SHALL decir que se activa a mano en cada sesión
