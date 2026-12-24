# gui-shell — delta

## REMOVED Requirements

### Requirement: Reparto ajustable entre la navegación y los proyectos

**Reason**: los destinos pasan a un riel al pie de la barra lateral y el árbol de
proyectos ocupa todo el alto. Ya no hay dos zonas cuyo alto repartir.
**Migration**: la preferencia de reparto guardada se ignora al leer el estado de
una versión anterior. El ancho de la barra y su pliegue se conservan.

### Requirement: Las pestañas abiertas se gobiernan desde la barra

**Reason**: con el árbol de conversaciones como contenido de la barra, la sección
de pestañas abiertas repite lo que el árbol ya marca en cada fila.
**Migration**: la conversación abierta lleva su marca en el árbol, y la tira de
pestañas sigue siendo donde se ordenan y se cierran. Cerrar una pestaña sigue sin
terminar la conversación, como exige «Varias sesiones abiertas a la vez en
pestañas».

## MODIFIED Requirements

### Requirement: Arquitectura visual de aplicación de escritorio
El shell SHALL organizarse en tres zonas persistentes: una **barra lateral** con
la acción primaria arriba, el árbol de proyectos y conversaciones como contenido
principal, un riel con los destinos —con icono, etiqueta y contador vivo de
permisos pendientes— y Ajustes abajo; una **franja superior** única con los
menús, el buscador de la paleta visible con su atajo y el indicador de permisos;
y una **barra de estado** inferior con conexión, versión del daemon, endpoint y
resumen de sesiones/permisos. El keymap vigente (1–5, `:`/Ctrl+K, `a`, `?`, Esc)
MUST conservarse; el riel es su representación visible, no su reemplazo.

#### Scenario: Tres zonas presentes
- **WHEN** se abre la superficie de escritorio
- **THEN** la barra lateral, la franja superior y la barra de estado SHALL estar presentes en toda vista

#### Scenario: Contadores vivos en el sidebar
- **WHILE** hay permisos pendientes
- **THEN** el destino Permisos del riel SHALL mostrar su contador actualizado
- **AND** cada proyecto del árbol SHALL contar las conversaciones que esperan a la persona

#### Scenario: La barra de estado dice la verdad de conexión
- **WHEN** el daemon está conectado
- **THEN** la barra de estado SHALL mostrar estado, versión y endpoint
- **AND** al perderse la conexión SHALL reflejarlo con la misma prioridad de señales vigente

#### Scenario: Una sola franja arriba
- **WHEN** se abre la superficie de escritorio
- **THEN** sobre la vista SHALL haber una sola franja con los menús, el buscador y el indicador de permisos

### Requirement: Paridad de vistas y modelo de navegación
La GUI SHALL presentar las vistas de primer nivel (Conversaciones, Método,
Permisos, Flota) con drill-in de detalle, con la misma semántica de estados que
la TUI: una sesión que pasa a `ended` durante la ejecución MUST permanecer
temporalmente accesible en la lista, y los estados vacíos (sin daemon, sin
conversaciones, sin proyecto, sin agentes) MUST enseñar el siguiente paso en vez
de una pantalla muda, manteniendo Conversaciones, Permisos y Flota usables sin
proyecto `.meltemi/`. El destino Método SHALL estar en el riel solo cuando el
proyecto activo lleva `.meltemi/`, y SHALL seguir alcanzable por su tecla y por
la paleta.

#### Scenario: Aterrizaje con daemon y sesiones
- **WHEN** se abre la GUI con el daemon accesible y al menos una sesión
- **THEN** la vista Conversaciones SHALL ser la vista de aterrizaje
- **AND** el chrome SHALL mostrar estado del daemon, ámbito de proyecto y el indicador de permisos

#### Scenario: Sesión finalizada sigue accesible
- **WHEN** una sesión pasa a `ended` mientras el usuario está en otra vista
- **THEN** la lista de Conversaciones SHALL retenerla temporalmente marcada como finalizada

#### Scenario: Solo Proyecto queda vacío sin `.meltemi/`
- **WHEN** el directorio de trabajo no es un proyecto `.meltemi/`
- **THEN** la vista Método SHALL mostrar el vacío con la acción de inicializar
- **AND** Conversaciones, Permisos y Flota SHALL seguir plenamente operativas

#### Scenario: Método no está en el riel sin el método
- **WHERE** el proyecto activo no lleva `.meltemi/`
- **THEN** el riel NO SHALL mostrar el destino Método
- **AND** la paleta SHALL ofrecer iniciar el método en ese proyecto

### Requirement: Árbol Proyecto → Sesiones en el sidebar
El sidebar SHALL presentar el árbol de los proyectos conocidos con sus
conversaciones, ocupando todo el alto que dejan la acción primaria y el riel, y
cada conversación SHALL mostrar su estado, su título, el avatar de su agente y
el nombre de su configuración, honrando la densidad y la escala de elevación del
design system normativo (`design-system/`). La fila de un proyecto SHALL decir
su nombre, su rama cuando es un repositorio y cuántas de sus conversaciones
esperan a la persona, y SHALL ofrecer abrir una conversación nueva en él. El
árbol SHALL recorrerse y plegarse con el teclado y SHALL anunciar el nivel de
cada fila. El árbol MUST NOT animar su layout cuando llegan o terminan sesiones:
nada se mueve bajo el cursor. WHERE la raíz de un proyecto ya no existe en
disco, su nodo SHALL ir a un grupo aparte, plegado, que dice cuántos son, y cada
uno SHALL decir la ruta que falta y ofrecer reubicarlo u olvidarlo; MUST NOT
desaparecer sin que la persona lo decida.

#### Scenario: Árbol con dos proyectos y sus sesiones
- **WHEN** hay sesiones en dos proyectos distintos
- **THEN** el sidebar SHALL mostrar un nodo por proyecto con sus conversaciones debajo
- **AND** cada conversación SHALL mostrar agente y configuración sin abrir el detalle

#### Scenario: Dos suscripciones del mismo agente distinguibles
- **WHEN** un proyecto tiene dos sesiones del mismo agente lanzadas con perfiles distintos
- **THEN** ambas SHALL mostrar el mismo avatar de agente
- **AND** SHALL distinguirse por el nombre de su configuración

#### Scenario: Proyecto ausente en disco marcado en el árbol
- **WHEN** el árbol incluye un proyecto cuya raíz ya no existe
- **THEN** su nodo SHALL estar en el grupo de proyectos sin carpeta, con símbolo y palabra
- **AND** SHALL ofrecer reubicarlo y olvidarlo en vez de desaparecer

#### Scenario: El árbol no salta bajo el cursor
- **WHILE** el usuario tiene el puntero sobre una sesión del árbol
- **WHEN** otra sesión arranca o termina
- **THEN** los controles bajo el puntero SHALL NOT desplazarse por animación de layout

#### Scenario: El árbol ocupa el alto de la barra
- **WHEN** la barra lateral está desplegada
- **THEN** entre la acción primaria y el riel SHALL estar solo el árbol
- **AND** su excedente SHALL desplazarse dentro de él

#### Scenario: El árbol se recorre con las flechas
- **WHEN** el foco está en la fila de un proyecto desplegado y se pulsa la flecha izquierda
- **THEN** el proyecto SHALL plegarse
- **AND** la flecha derecha SHALL desplegarlo de nuevo

### Requirement: Las sesiones de cada proyecto se agrupan por lo que piden

Dentro de cada nodo de proyecto del árbol de la barra lateral, las
conversaciones SHALL ordenarse por estado, en orden de señal: las que esperan
una decisión (`waiting_permission`), las que esperan una instrucción
(`waiting_instruction`), las que trabajan (`active`, `starting`), las que
fallaron y las que están en pausa o detenidas. Las cuatro primeras NO SHALL
llevar cabecera de grupo: cada fila SHALL decir su estado con glifo y palabra. Las que están en pausa SHALL
formar un grupo con su palabra y su cuenta, acotado a las más recientes, que
ofrece «Ver todas» hacia la vista Conversaciones; sin ninguna, el grupo NO SHALL
dibujarse. Cada fila SHALL ocupar dos líneas: el glifo de estado y el título —o
el agente y el identificador corto cuando no hay título—, y debajo el avatar del
agente, el nombre de su configuración y la edad o lo que espera, con la palabra
canónica del estado como nombre accesible. SHALL marcar con forma y palabra si
la conversación está abierta en una pestaña. Un cambio de estado SHALL mover la
fila a su sitio sin animar el layout: nada se mueve bajo el cursor mientras se
decide un permiso.

#### Scenario: Cuatro estados, cuatro cubetas en orden de señal

- **WHEN** un proyecto tiene sesiones en `waiting_permission`, `active`,
  `waiting_instruction` y en pausa
- **THEN** su nodo SHALL listarlas en este orden: esperan tu decisión, listas
  para tu instrucción, trabajando, en pausa
- **AND** solo las que están en pausa SHALL llevar cabecera, con su cuenta

#### Scenario: Una cubeta vacía no ocupa sitio

- **WHEN** ninguna conversación del proyecto está en pausa
- **THEN** la cabecera de ese grupo NO SHALL dibujarse

#### Scenario: La fila dice el título y si está abierta

- **WHEN** una sesión con título y configuración está abierta en una pestaña
- **THEN** su fila SHALL mostrar el estado, el título, el avatar y el nombre de
  la configuración
- **AND** SHALL marcar que está abierta con forma y palabra, no con color solo
- **AND** activarla SHALL enfocar su pestaña sin crear otra

#### Scenario: Las detenidas no desbordan la barra

- **WHEN** un proyecto tiene más conversaciones en pausa que el tope del grupo
- **THEN** el grupo SHALL mostrar solo las más recientes
- **AND** SHALL ofrecer «Ver todas» que lleva a la vista Conversaciones con el
  proyecto conmutado

#### Scenario: Un cambio de estado salta de cubeta sin animarse

- **WHEN** una sesión que trabaja pasa a esperar un permiso
- **THEN** su fila SHALL aparecer antes que las que trabajan en el siguiente
  refresco
- **AND** ningún elemento de la barra SHALL animar su posición

#### Scenario: La que falló no se esconde en el grupo

- **WHEN** una conversación queda en pausa porque su agente no arrancó
- **THEN** su fila SHALL listarse antes del grupo de las que están en pausa
- **AND** SHALL decir que falló con glifo y palabra

#### Scenario: La fila dice lo que espera

- **WHEN** una conversación espera una decisión de la persona
- **THEN** la segunda línea de su fila SHALL decirlo con palabras

## ADDED Requirements

### Requirement: La conversación empieza cerca del borde superior

Con el daemon conectado y la densidad estándar, la primera línea de la
conversación de una sesión SHALL quedar a menos de 120 px del borde superior de
la ventana. Sobre ella SHALL haber solo la franja superior, la tira de pestañas
y la cabecera de la sesión. El título y el rastro de la vista NO SHALL ocupar
una franja propia.

#### Scenario: Tres franjas y no más

- **WHEN** se abre una sesión con el daemon conectado y avisos activos
- **THEN** sobre la conversación SHALL haber la franja superior, la tira de pestañas y la cabecera de la sesión
- **AND** la conversación SHALL empezar a menos de 120 px del borde superior de la ventana

#### Scenario: Una vista sin sesión lleva su título dentro

- **WHEN** se abre la vista Flota
- **THEN** su título SHALL estar dentro de la vista y no en la franja superior

### Requirement: Los destinos viven en un riel al pie de la barra

La barra lateral SHALL mostrar los destinos —Conversaciones, Método, Permisos,
Flota y Uso— en un riel al pie del árbol, cada uno con icono y palabra, con el
destino actual marcado por forma y palabra. WHERE la barra no da para las
palabras, estas SHALL ceder y los iconos SHALL conservar su nombre accesible.
Plegada la barra, el riel SHALL dibujarse en vertical con los mismos destinos y
la cuenta de permisos. El compositor y el editor NO SHALL ser destinos del riel.

#### Scenario: El riel lleva a cada destino

- **WHEN** la persona activa Flota en el riel
- **THEN** la vista Flota SHALL abrirse
- **AND** el riel SHALL marcarla como la actual

#### Scenario: Estrecha, el riel conserva los nombres

- **WHERE** la barra está en su ancho mínimo
- **THEN** cada destino del riel SHALL conservar su icono y su nombre accesible

#### Scenario: Plegada, el riel sigue entero

- **WHILE** la barra está plegada
- **THEN** los destinos SHALL seguir alcanzables con puntero y con teclado
- **AND** la cuenta de permisos SHALL seguir visible

### Requirement: Nueva conversación está en lo alto de la barra

La barra lateral SHALL llevar arriba la acción de abrir una conversación nueva,
como único control sólido de la zona y con su atajo. Activarla SHALL abrir el
compositor de una conversación nueva en el proyecto activo, y la fila de cada
proyecto SHALL ofrecer la misma acción para ese proyecto. Plegada la barra, la
acción SHALL seguir presente con su nombre accesible. La franja superior NO
SHALL llevar esa acción.

#### Scenario: Nueva conversación abre el compositor

- **WHEN** la persona activa la acción en lo alto de la barra
- **THEN** SHALL abrirse el compositor de una conversación nueva en el proyecto activo

#### Scenario: Desde la fila de un proyecto, en ese proyecto

- **WHEN** la persona activa la acción en la fila de otro proyecto
- **THEN** el compositor SHALL abrirse con ese proyecto elegido

#### Scenario: Un proyecto sin conversaciones enseña el siguiente paso

- **WHEN** se despliega un proyecto que no tiene conversaciones
- **THEN** SHALL decirlo y ofrecer abrir una
