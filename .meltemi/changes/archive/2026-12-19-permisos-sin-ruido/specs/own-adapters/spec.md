# own-adapters — delta

## MODIFIED Requirements

### Requirement: Hechos de la herramienta en la petición de permiso
La petición de permiso que un adaptador propio releva SHALL llevar los hechos
de la herramienta que las reglas y el aprobador leen: la entrada que la
herramienta recibió como `rawInput`, sin editar, y la ruta que nombra en
`locations`. Cuando el proveedor no repite esos hechos en su pregunta, el
adaptador SHALL tomarlos de la llamada que la sesión ya transmitió con el mismo
id. Una aprobación que concede algo distinto de la llamada —un acceso de red,
la entrada a un terminal que ya corre, una raíz de escritura para el resto de
la sesión— MUST NOT llevar el comando de la llamada. Un cambio que toca más de un
archivo SHALL llevar todas sus rutas, y se concede para todas o para ninguna.

#### Scenario: La petición lleva la entrada y la ruta
- **WHEN** el CLI pilotado pide permiso para escribir un archivo o ejecutar un comando
- **THEN** la petición SHALL llevar su entrada como `rawInput` y la ruta en `locations`
- **AND** una regla por prefijo de comando o de ruta SHALL poder decidirla sin escalar al humano

#### Scenario: La aprobación de un comando lleva el comando del ítem
- **WHEN** el servidor pilotado pide aprobar un comando que anunció antes como ítem
- **THEN** la petición SHALL llevar el título y el comando de ese ítem

#### Scenario: Lo que concede otra cosa no hereda el comando
- **WHEN** la aprobación de un comando es en realidad un acceso de red o la entrada a un terminal que ya corre
- **THEN** la petición SHALL NOT llevar el comando del ítem

#### Scenario: Un cambio de varios archivos lleva todas sus rutas
- **WHEN** el servidor pilotado pide aprobar un cambio que toca más de un archivo
- **THEN** la petición SHALL llevar la ruta de cada uno
- **AND** una regla por prefijo de ruta SHALL concederla solo si los alcanza a todos

## ADDED Requirements

### Requirement: Una llamada se pregunta una sola vez

WHEN el CLI pilotado consulta su herramienta de permisos por una llamada que la
compuerta previa ya resolvió, el adaptador SHALL contestar con esa misma decisión
sin emitir otra petición. La coincidencia MUST exigir el mismo identificador de
llamada, la misma herramienta y los mismos argumentos, y MUST valer una sola vez.
WHERE falte el identificador o algo difiera, el adaptador SHALL preguntar. La
compuerta previa SHALL seguir corriendo ante toda llamada.

#### Scenario: Una ruta protegida por el CLI no pregunta dos veces
- **WHEN** la persona concede escribir en `.claude/agents/` y el CLI consulta por la misma llamada
- **THEN** el daemon SHALL haber recibido una sola petición
- **AND** la llamada SHALL ejecutarse

#### Scenario: Otros argumentos vuelven a preguntar
- **WHEN** la segunda consulta trae el mismo identificador con argumentos distintos
- **THEN** el adaptador SHALL emitir una petición nueva

#### Scenario: Una decisión no vale para la llamada siguiente
- **WHEN** el CLI consulta dos veces después de una sola concesión
- **THEN** la segunda consulta SHALL emitir una petición

### Requirement: La respuesta a una pregunta del agente llega entera

WHEN la persona contesta una pregunta del agente, la compuerta previa SHALL
entregar al CLI la respuesta elegida en la forma que el proveedor documenta. La
pregunta NO SHALL presentarse otra vez.

#### Scenario: La pregunta se contesta una vez y el agente la lee
- **WHEN** el agente pregunta con opciones y la persona elige una
- **THEN** el CLI SHALL recibir la opción elegida
- **AND** la persona NO SHALL ver la misma pregunta de nuevo

### Requirement: La petición muestra el cambio en el formato estándar

La petición de una escritura o de una edición SHALL llevar el cambio como `diff`
del protocolo ACP, con el contenido anterior cuando el archivo existe, aunque solo
se pueda leer en parte. Una búsqueda SHALL nombrar el directorio donde empieza y
lo que su patrón quiere, y un comando de cualquier shell del CLI SHALL declararse
como ejecución. Un cambio que borra o mueve un archivo SHALL declararse como tal,
con su destino. El contenido anterior viaja antes de que nadie decida y queda en el
registro: el adaptador SHALL leerlo solo de un archivo del proyecto y NO SHALL
leerlo de uno que suele guardar secretos.

#### Scenario: Escribir un archivo nuevo muestra sus líneas
- **WHEN** el CLI pide permiso para escribir un archivo que no existe
- **THEN** la petición SHALL llevar un `diff` con el contenido nuevo y sin anterior

#### Scenario: Una sobrescritura no se anuncia como archivo nuevo
- **WHEN** el CLI pide escribir un archivo que existe y no se puede leer entero
- **THEN** la petición SHALL NOT presentarlo como un archivo nuevo

#### Scenario: Mostrar un cambio no copia un secreto
- **WHEN** el CLI pide sobrescribir `.env`, un archivo de credenciales o uno de fuera del proyecto
- **THEN** la petición SHALL NOT llevar su contenido anterior
- **AND** SHALL NOT presentarlo como un archivo nuevo

#### Scenario: Un patrón que sale del proyecto pregunta
- **WHEN** el CLI pide buscar con un patrón que empieza en otra raíz o sube de carpeta
- **THEN** la petición SHALL nombrar el lugar al que lleva, o ninguno si no se puede saber

#### Scenario: Un cambio que mueve o borra dice lo que hace
- **WHEN** el servidor pilotado pide aprobar un cambio que mueve un archivo a otra ruta
- **THEN** la petición SHALL declararse como traslado y llevar las dos rutas

#### Scenario: Un comando de PowerShell es una ejecución
- **WHEN** el CLI pide permiso para su herramienta `PowerShell`
- **THEN** la petición SHALL declararse como ejecución y llevar el comando
