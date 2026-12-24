# gui-shell — delta

## ADDED Requirements

### Requirement: Las reglas que trae un proyecto se ven y se aceptan

La vista de permisos SHALL mostrar, por proyecto, las reglas que trae su archivo:
las que esperan aceptación, las aceptadas en este equipo y las restricciones, cada
una en palabras y con el archivo que las guarda. Para las que esperan SHALL ofrecer
aceptarlas todas, revisarlas una a una y dejarlas sin aceptar, y para las aceptadas
SHALL ofrecer retirar la aceptación. Una regla que no nombra comando ni ruta SHALL
ir marcada con símbolo y frase, y aceptarla junto con las demás SHALL pedir una
confirmación que la nombre. WHERE el daemon rehúsa porque el archivo cambió, la
vista SHALL decirlo y volver a leer las reglas. La vista SHALL decir que sin
aceptar se puede trabajar y que una regla aceptada del proyecto pesa más que las
reglas globales del usuario.

El menú de autonomía del compositor SHALL decir cuántas reglas del proyecto
esperan y SHALL llevar a revisarlas. Una petición que una regla sin aceptar habría
concedido SHALL decirlo y SHALL llevar a revisarlas. WHEN un proyecto pasa a tener
reglas nuevas que esperan, la superficie SHALL avisar con el nombre del proyecto y
cuántas son. Dejar reglas sin aceptar NO SHALL impedir abrir ni usar una sesión.

#### Scenario: Un proyecto con reglas que esperan las muestra en palabras
- **WHEN** la persona abre los permisos de un proyecto con tres reglas `allow` sin aceptar
- **THEN** SHALL ver las tres en palabras, con su archivo y las tres salidas
- **AND** NO SHALL ver identificadores del contrato

#### Scenario: Aceptar todas con una regla amplia pide confirmación
- **WHERE** una de las reglas que esperan permite ejecutar cualquier comando
- **WHEN** la persona elige aceptarlas todas
- **THEN** la superficie SHALL pedir una confirmación que nombre esa regla
- **AND** SHALL aceptar solo cuando la persona confirma

#### Scenario: Dejar sin aceptar no bloquea el compositor
- **WHEN** la persona deja sin aceptar las reglas de un proyecto
- **THEN** SHALL poder enviar una instrucción en ese proyecto
- **AND** la superficie NO SHALL volver a avisar hasta que haya una regla nueva

#### Scenario: La petición explica por qué pregunta
- **WHEN** espera una petición que una regla sin aceptar habría concedido
- **THEN** la petición SHALL decir que una regla del proyecto la permitiría y que no rige por no estar aceptada

#### Scenario: Las reglas cambiaron mientras se miraban
- **WHEN** la persona acepta y el daemon rehúsa porque el archivo cambió
- **THEN** la vista SHALL decirlo y mostrar las reglas como están ahora
- **AND** ninguna SHALL figurar como aceptada por ese gesto
