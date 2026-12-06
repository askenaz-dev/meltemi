# update-channel — delta

## ADDED Requirements

### Requirement: El paquete de Forge se actualiza entero y en su carpeta

El paquete de Forge SHALL actualizarse como una unidad, en la misma carpeta, con la
combinación de piezas que su release declara. La actualización NO SHALL tocar sus datos
locales —estado, sesiones, proyectos y perfiles adoptados— y, si la versión nueva no
arranca, SHALL volver a la anterior. Dentro de un paquete, ninguna pieza SHALL
actualizarse por separado.

#### Scenario: Los datos del usuario se quedan

- **WHEN** el paquete de Forge se actualiza
- **THEN** su carpeta de datos locales SHALL quedar idéntica

#### Scenario: Si no arranca, vuelve la anterior

- **IF** la versión nueva del paquete no arranca
- **THEN** la actualización SHALL restaurar la versión anterior y decir por qué

### Requirement: Los perfiles y los skills se adoptan por proyecto

Una versión nueva de un perfil de Forge o de un skill instalado en un proyecto SHALL
ofrecerse por proyecto y adoptarse solo si el usuario acepta. Las sesiones anteriores
SHALL conservar la versión con la que empezaron. Una copia de un skill que el usuario
cambió NO SHALL reemplazarse.

#### Scenario: Las sesiones anteriores se pueden reanudar

- **WHEN** un proyecto adopta la versión nueva de su perfil
- **THEN** las sesiones anteriores SHALL poder reanudarse con la versión que usaron

#### Scenario: Un skill cambiado a mano se queda

- **IF** la copia instalada de un skill no coincide con la que se instaló
- **THEN** la actualización SHALL dejarla y decir que fue cambiada
