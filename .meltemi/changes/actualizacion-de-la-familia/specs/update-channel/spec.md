# update-channel — delta

## ADDED Requirements

### Requirement: El cliente sabe qué hay de nuevo en lo que tiene instalado

El cliente SHALL poder consultar, para cada pieza de Meltemi instalada en la máquina,
si su última release es más nueva que la instalada, y SHALL decirlo en una sola lista
con la versión instalada y la nueva de cada una. El escritorio SHALL consultarlo al
abrir y como mucho una vez al día. La consulta SHALL poder apagarse desde Ajustes y
desde la configuración, y apagada NO SHALL hacerse. Sin red, el cliente SHALL decir
que no pudo consultar, sin bloquear nada más.

#### Scenario: Una versión nueva se dice con lo que cambia

- **WHEN** la última release de una pieza instalada es más nueva que la instalada
- **THEN** el cliente SHALL nombrar esa pieza con su versión instalada y la nueva

#### Scenario: Al día no hay aviso

- **WHEN** ninguna pieza instalada tiene una release más nueva
- **THEN** el escritorio NO SHALL mostrar aviso alguno

#### Scenario: Apagada no se consulta

- **WHILE** la consulta está apagada
- **THEN** el cliente NO SHALL hacer ninguna petición de red para buscar versiones

#### Scenario: Sin red se dice y se sigue

- **IF** la consulta no obtiene respuesta
- **THEN** el cliente SHALL decir que no pudo consultar
- **AND** todo lo demás SHALL seguir funcionando

### Requirement: Nada se instala sin que el usuario lo pida

El cliente NO SHALL descargar ni instalar una versión nueva sin un gesto explícito del
usuario. Una actualización que reemplaza binarios en uso SHALL esperar a que ninguna
sesión esté trabajando, o SHALL pedir permiso para detenerlas.

#### Scenario: El aviso no actualiza

- **WHEN** el escritorio avisa de una versión nueva
- **THEN** NO SHALL descargar nada hasta que el usuario elija actualizar

#### Scenario: Una sesión trabajando detiene la actualización

- **WHILE** una sesión está trabajando
- **WHEN** el usuario elige una actualización que reemplaza el daemon
- **THEN** el cliente SHALL decir qué sesiones terminarían y SHALL esperar su confirmación

### Requirement: Toda descarga se verifica antes de abrirse

Todo archivo que el actualizador descarga SHALL compararse con el checksum que publica
su release antes de abrirse, instalarse o descomprimirse, y SHALL rechazarse si no
coincide. Las descargas SHALL hacerse con el programa de red que trae el sistema, y el
workspace NO SHALL incorporar un cliente HTTP ni una pila TLS para ello.

#### Scenario: Un checksum que no coincide no se abre

- **IF** el archivo descargado no coincide con el checksum publicado
- **THEN** el actualizador SHALL rechazarlo, borrarlo y decirlo
- **AND** NO SHALL abrirlo ni instalarlo

### Requirement: Cada instalación se actualiza a su manera

El cliente SHALL reconocer cómo se instaló cada pieza y SHALL aplicar la actualización
por esa vía. Lo instalado por un gestor de paquetes SHALL actualizarse con el comando de
ese gestor, que el cliente SHALL mostrar sin ejecutarlo. Lo que se actualiza por su
cuenta —la web, el MCP alojado, la extensión del editor y los plugins de las tiendas de
agentes— SHALL nombrarse como al día.

#### Scenario: Lo del gestor lo actualiza el gestor

- **WHEN** una pieza instalada por un gestor de paquetes tiene versión nueva
- **THEN** el cliente SHALL mostrar el comando de ese gestor
- **AND** NO SHALL reemplazar sus archivos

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

### Requirement: El daemon no consulta nada

El daemon NO SHALL hacer ninguna petición de red para buscar o descargar versiones.

#### Scenario: Sin cliente no hay consulta

- **WHILE** solo el daemon está en ejecución
- **THEN** NO SHALL producirse ninguna consulta de versión
