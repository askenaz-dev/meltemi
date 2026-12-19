# own-adapters — delta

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
del protocolo ACP, con el contenido anterior cuando el archivo existe. Una
búsqueda sin ruta SHALL nombrar el directorio de trabajo donde busca, y un
comando de cualquier shell del CLI SHALL declararse como ejecución.

#### Scenario: Escribir un archivo nuevo muestra sus líneas
- **WHEN** el CLI pide permiso para escribir un archivo que no existe
- **THEN** la petición SHALL llevar un `diff` con el contenido nuevo y sin anterior

#### Scenario: Un comando de PowerShell es una ejecución
- **WHEN** el CLI pide permiso para su herramienta `PowerShell`
- **THEN** la petición SHALL declararse como ejecución y llevar el comando
