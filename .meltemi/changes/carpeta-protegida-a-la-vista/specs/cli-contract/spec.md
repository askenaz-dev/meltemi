# cli-contract — delta

## MODIFIED Requirements

### Requirement: Diagnóstico local con doctor
El subcomando `doctor` SHALL imprimir un informe compuesto en el cliente sin RPC
nuevo: la versión del cliente y la del daemon y si coinciden, el endpoint y si
responde, las carpetas de datos y de configuración, la configuración de
usuario, cada agente listo o con una capa a medias con su remedio, los no
detectados en una fila, `git` y `ssh`, y las últimas líneas de error del log del
daemon. Cada fila SHALL decir su estado con un glifo con gemelo ASCII y una
palabra, y su remedio cuando lo hay. `doctor` NO SHALL arrancar un daemon ni
ejecutar el binario de ningún agente, y ningún paso SHALL esperar sin tope.
Con `--json` el informe SHALL salir como JSON. El comando SHALL salir con `0`
si ninguna fila falla y con `14` si alguna falla.

WHERE el sistema es Windows, el informe SHALL llevar además una fila sobre el
acceso controlado a carpetas: si bloquea, y qué agentes detectados no figuran entre
las aplicaciones permitidas o no se pueden comprobar, con sus dos remedios —permitir
el ejecutable en Seguridad de Windows, o trabajar fuera de las carpetas protegidas—.
Esa fila SHALL leerse del registro del sistema sin lanzar ningún proceso y NO SHALL
ser nunca una falla. WHERE el ajuste no se pueda leer, o no se pueda saber qué
programa escribe por un agente, la fila SHALL decir «sin comprobar». La fila NO
SHALL incluir la lista de carpetas ni la de aplicaciones del usuario, NO SHALL
recomendar desactivar la protección, y `doctor` NO SHALL cambiar ese ajuste. En
macOS y Linux la fila NO SHALL existir.

#### Scenario: El diagnóstico funciona sin daemon y no arranca ninguno
- **WHEN** se corre `doctor` contra un endpoint donde nada responde
- **THEN** el informe SHALL salir entero, con la fila del daemon en falla y su remedio
- **AND** SHALL NOT haber arrancado un daemon
- **AND** el comando SHALL salir con `14`

#### Scenario: Cada problema dice su remedio
- **WHEN** la flota tiene un agente con una capa a medias
- **THEN** su fila SHALL decir el estado y el remedio que la flota declara

#### Scenario: El diagnóstico se lee como JSON
- **WHEN** se corre `doctor --json`
- **THEN** stdout SHALL ser un objeto JSON con cada fila, su id, su estado y sus hechos

#### Scenario: Un agente sin permitir bajo la protección es un aviso con dos remedios
- **WHERE** el acceso controlado a carpetas bloquea y el ejecutable de un agente detectado no figura entre las aplicaciones permitidas
- **WHEN** se corre `doctor`
- **THEN** la fila SHALL estar en aviso, nombrar el agente y la ruta de su ejecutable y dar los dos remedios
- **AND** el comando SHALL salir con `0` si ninguna otra fila falla

#### Scenario: Lo que no se puede leer no se da por bueno
- **WHEN** se corre `doctor` y el ajuste no se puede leer
- **THEN** la fila SHALL decir «sin comprobar» y el motivo
- **AND** NO SHALL decir que está bien

#### Scenario: Fuera de Windows no hay fila
- **WHEN** se corre `doctor --json` en macOS o en Linux
- **THEN** el informe NO SHALL contener la fila del acceso controlado a carpetas
