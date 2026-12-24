# session-history — delta

## ADDED Requirements

### Requirement: Los cambios de una sesión se leen por contrato

El daemon SHALL ofrecer los archivos que cambiaron en el árbol de una sesión
desde su punto de restauración: ruta, clase del cambio, líneas añadidas y
quitadas y si el archivo es binario. SHALL ofrecer el diff de un archivo, con un
tope y la marca de que se truncó. La respuesta SHALL decir contra qué punto se
compara y cuándo se tomó. WHERE la sesión no tiene punto de restauración, SHALL
decirlo y SHALL ofrecer los archivos que el agente tocó según su registro, sin
diff. La lectura NO SHALL cambiar nada en el árbol ni en el repositorio, y SHALL
valer para una sesión terminada mientras su punto exista.

#### Scenario: Un archivo nuevo y uno modificado

- **WHERE** una sesión con punto de restauración añadió un archivo y modificó otro
- **WHEN** un cliente pide sus cambios
- **THEN** la respuesta SHALL listar los dos con su clase y sus cuentas de líneas
- **AND** SHALL decir cuándo se tomó el punto

#### Scenario: El diff de un archivo

- **WHEN** un cliente pide el diff de un archivo cambiado
- **THEN** la respuesta SHALL contener el diff desde el punto de restauración

#### Scenario: Un diff demasiado grande se trunca y lo dice

- **WHEN** el diff de un archivo excede el tope
- **THEN** la respuesta SHALL llegar truncada y marcada como tal

#### Scenario: Sin punto de restauración se dice

- **WHERE** la carpeta de la sesión no es un repositorio
- **WHEN** un cliente pide sus cambios
- **THEN** la respuesta SHALL decir que no hay punto
- **AND** SHALL listar los archivos que el agente tocó según el registro

#### Scenario: Leer no cambia nada

- **WHEN** un cliente pide los cambios de una sesión
- **THEN** el índice, las ramas y los archivos del repositorio SHALL quedar como estaban
