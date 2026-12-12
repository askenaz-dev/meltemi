## ADDED Requirements

### Requirement: Lectura contextual de la sesión y del resultado

El compañero SHALL ofrecer un detalle de sesión y la lectura del diff de una
calle. Los datos SHALL corresponder a la sesión o calle elegida. El detalle
SHALL permitir volver al origen conservando la selección y el borrador local.

#### Scenario: Volver a dirigir una sesión

- **WHEN** una persona abre una sesión, escribe y vuelve a la lista
- **THEN** puede retomar el borrador de la misma sesión y ver su actividad reciente

#### Scenario: Leer un archivo de una calle

- **WHEN** una persona selecciona una calle con cambios
- **THEN** puede leer un archivo y sus fragmentos con señales de adición y borrado
- **AND** volver lleva a la lista con el mismo proyecto y elemento

#### Scenario: Se abre el permiso de la sesión

- **WHEN** la sesión visible tiene una petición vigente
- **THEN** revisar el permiso abre esa petición por su identificador

### Requirement: Confirmación secundaria de una huella cambiada

El compañero SHALL pedir confirmación explícita antes de sustituir una huella
SSH cambiada y conservar la anterior si se cancela.

#### Scenario: Se cancela el cambio de huella

- **WHEN** una persona cancela la confirmación tras ver la huella cambiada
- **THEN** el compañero sigue mostrando el rechazo sin borrar la huella anterior
