

### Requirement: El cliente sabe qué hay de nuevo en lo que tiene instalado

El cliente SHALL poder consultar, para cada pieza de Meltemi instalada en la
máquina —el núcleo, el escritorio y el CLI de Diagrams—, si su última release es
más nueva que la instalada, y SHALL decirlo en una sola lista con la versión
instalada y la nueva de cada una. El escritorio SHALL consultarlo al abrir y
también mientras sigue abierto, como mucho una vez al día. Esa consulta automática SHALL poder apagarse desde Ajustes
y desde la configuración, y apagada NO SHALL hacerse; la consulta que el usuario
pide SHALL hacerse siempre. Sin respuesta, el cliente SHALL decir que no pudo
consultar, sin bloquear nada más.

#### Scenario: Una versión nueva se nombra con las dos versiones

- **WHEN** la última release de una pieza instalada es más nueva que la instalada
- **THEN** el cliente SHALL nombrar esa pieza con su versión instalada y la nueva

#### Scenario: Al día no hay aviso

- **WHEN** ninguna pieza instalada tiene una release más nueva
- **THEN** el escritorio NO SHALL mostrar aviso alguno

#### Scenario: Una consulta reciente no se repite

- **WHEN** el escritorio abre y la última consulta automática tiene menos de un día
- **THEN** NO SHALL hacer ninguna petición de red
- **AND** SHALL comparar las versiones guardadas con lo instalado ahora

#### Scenario: Una aplicación abierta varios días se entera

- **WHILE** el escritorio sigue abierto
- **WHEN** pasa más de un día desde la última consulta automática
- **THEN** SHALL consultar sin que nadie lo pida

#### Scenario: Apagada no se consulta sola

- **WHILE** la consulta automática está apagada en Ajustes o en la configuración
- **WHEN** el escritorio abre o sigue abierto
- **THEN** NO SHALL hacer ninguna petición de red para buscar versiones

#### Scenario: Sin red se dice y se sigue

- **IF** la consulta no obtiene respuesta
- **THEN** el cliente SHALL decir que no pudo consultar
- **AND** todo lo demás SHALL seguir funcionando

#### Scenario: Una compilación desde el código no avisa

- **WHEN** el cliente corre desde un árbol de compilación
- **THEN** SHALL nombrarlo como compilado desde el código
- **AND** NO SHALL ofrecer actualizarlo

### Requirement: La consulta no envía nada del usuario

Cada consulta SHALL ser una petición sin autenticar a la release pública de la
pieza, y NO SHALL llevar ningún identificador: ni la versión instalada, ni la
máquina, ni el usuario, ni cabeceras propias de Meltemi.

#### Scenario: Lo que viaja es la dirección pública

- **WHEN** el cliente consulta la última versión del IDE
- **THEN** la única petición SHALL ser la del manifiesto de la última release pública

### Requirement: Nada se instala sin que el usuario lo pida

El cliente NO SHALL descargar ni instalar una versión nueva sin un gesto explícito
del usuario. Una actualización que reemplaza binarios en uso SHALL esperar a que
ninguna sesión esté viva, o SHALL nombrar las sesiones que terminarían y esperar
la confirmación de una persona.

#### Scenario: El aviso no actualiza

- **WHEN** el escritorio avisa de una versión nueva
- **THEN** NO SHALL descargar nada hasta que el usuario elija actualizar

#### Scenario: Una sesión viva detiene la actualización del núcleo

- **WHILE** una sesión está viva en el daemon local
- **WHEN** el usuario elige actualizar el núcleo
- **THEN** el cliente SHALL nombrar las sesiones que terminarían
- **AND** NO SHALL detener el daemon sin su confirmación

### Requirement: Toda descarga se verifica antes de abrirse

Todo archivo que el actualizador descarga SHALL compararse con el checksum que
publica la misma release antes de abrirse, instalarse o descomprimirse, y SHALL
rechazarse si no coincide. Cuando `gh` esté instalado, SHALL además verificarse
la atestación de la release, y SHALL rechazarse si no se verifica. Las descargas
SHALL hacerse con el programa de red que trae el sistema, y el workspace NO SHALL
incorporar un cliente HTTP ni una pila TLS para ello.

#### Scenario: Un checksum que no coincide no se abre

- **IF** el archivo descargado no coincide con el checksum publicado
- **THEN** el actualizador SHALL rechazarlo, borrarlo y decirlo
- **AND** NO SHALL abrirlo ni instalarlo

#### Scenario: Todos los archivos son de la misma release

- **WHEN** se publica una release nueva entre la consulta y la descarga
- **THEN** el archivo y su checksum SHALL salir de la release que se consultó

### Requirement: Cada instalación se actualiza a su manera

El cliente SHALL reconocer cómo se instaló cada pieza y SHALL aplicar la
actualización por esa vía: el núcleo instalado por script o archivo, en su
carpeta; el escritorio, con su instalador; el CLI de Diagrams instalado con npm,
con npm. Lo instalado por otro gestor de paquetes SHALL actualizarse con el
comando de ese gestor, que el cliente SHALL mostrar sin ejecutarlo. Una pieza
dentro de un paquete de Forge NO SHALL actualizarse por separado. Lo que se
actualiza por su cuenta —la web, el MCP alojado, la extensión del editor y los
plugins de las tiendas de agentes— SHALL nombrarse como al día.

#### Scenario: Lo del gestor lo actualiza el gestor

- **WHEN** una pieza instalada por Homebrew, Scoop o winget tiene versión nueva
- **THEN** el cliente SHALL mostrar el comando de ese gestor
- **AND** NO SHALL reemplazar sus archivos

#### Scenario: Dentro de un paquete de Forge no se actualiza una pieza suelta

- **WHEN** una pieza corre dentro de un paquete de Forge
- **THEN** el cliente SHALL decir que se actualiza con el paquete
- **AND** NO SHALL ofrecer actualizarla por separado

#### Scenario: Un reemplazo que falla a medias vuelve atrás

- **IF** reemplazar un binario del núcleo falla después de reemplazar otros
- **THEN** el cliente SHALL restaurar los que ya había reemplazado
- **AND** SHALL decir qué falló

### Requirement: El daemon no consulta nada

El daemon NO SHALL hacer ninguna petición de red para buscar o descargar
versiones.

#### Scenario: Sin cliente no hay consulta

- **WHILE** solo el daemon está en ejecución
- **THEN** NO SHALL producirse ninguna consulta de versión
