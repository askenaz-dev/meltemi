# project-registry — delta

## ADDED Requirements

### Requirement: El listado dice si la carpeta del proyecto está protegida

`project/list` SHALL decir, de cada proyecto cuya raíz resuelta queda dentro de una
carpeta que el sistema protege contra las escrituras de aplicaciones no permitidas,
cuál es esa carpeta y, de cada agente detectado, si su ejecutable figura como
permitido, no figura o no se puede saber. El daemon SHALL leer ese ajuste en cada
consulta, sin lanzar ningún proceso, y NO SHALL guardarlo. Un proyecto fuera de
esas carpetas, o en un sistema sin esa protección, NO SHALL llevar el dato. La
respuesta NO SHALL incluir la lista de carpetas ni la de aplicaciones del usuario.

El daemon NO SHALL cambiar ese ajuste, ni añadir a su lista de aplicaciones
permitidas un ejecutable propio o de un agente, ni pedir privilegios para hacerlo.
El subcomando de la CLI que lista los proyectos SHALL decir el dato bajo el
proyecto.

#### Scenario: Un proyecto en una carpeta protegida lo dice
- **WHERE** el acceso controlado a carpetas bloquea y el ejecutable de un agente detectado no figura como permitido
- **WHEN** un cliente invoca `project/list` con un proyecto registrado dentro de Documentos
- **THEN** su entrada SHALL decir la carpeta protegida y que ese agente no figura como permitido

#### Scenario: Permitir el ejecutable se refleja en la consulta siguiente
- **WHEN** la persona permite el ejecutable en el sistema y el cliente vuelve a invocar `project/list`
- **THEN** la entrada SHALL decir que ese agente figura como permitido

#### Scenario: Un proyecto fuera de las carpetas protegidas no lleva el dato
- **WHEN** un cliente invoca `project/list` con un proyecto fuera de toda carpeta protegida, o en macOS o Linux
- **THEN** su entrada NO SHALL llevar el dato

#### Scenario: Consultar no cambia el ajuste
- **WHEN** el daemon responde `project/list` con un proyecto en una carpeta protegida
- **THEN** el ajuste del sistema y sus listas SHALL quedar como estaban
