# mobile-companion — delta

## ADDED Requirements

### Requirement: Cambios, Registro y Tareas de una sesión en el teléfono

Una sesión abierta en el compañero SHALL ofrecer, desde un control de su
cabecera, los cambios de la sesión, su registro y sus tareas, cada uno como una
hoja a pantalla completa con un control para volver. Cambios SHALL usar el mismo
lector de diff que la revisión del compañero. Tareas SHALL mostrar trabajadores
y cola, de solo lectura salvo detener un trabajador, que SHALL pedir
confirmación. Los controles SHALL medir al menos el objetivo táctil mínimo.

#### Scenario: Los cambios se leen desde el teléfono

- **WHEN** la persona abre Cambios en una sesión
- **THEN** SHALL ver los archivos cambiados y, al tocar uno, su diff

#### Scenario: Volver regresa a la sesión

- **WHEN** la persona vuelve desde una hoja
- **THEN** SHALL quedar en la sesión, donde estaba leyendo

#### Scenario: Detener un trabajador se confirma

- **WHEN** la persona pide detener un trabajador desde Tareas
- **THEN** el compañero SHALL pedir confirmación antes de detenerlo
