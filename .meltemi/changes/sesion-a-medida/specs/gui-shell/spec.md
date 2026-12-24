# gui-shell — delta

## ADDED Requirements

### Requirement: El compositor de una sesión nueva elige servidores MCP y skills

El compositor de una sesión nueva SHALL mostrar en una ficha cuántos servidores MCP
recibirá la sesión, de cuántos, y SHALL permitir encender y apagar cada uno. Cada
servidor SHALL mostrarse con su origen —de la persona, del proyecto o de Meltemi—.
Los que añade Meltemi SHALL mostrarse sin interruptor, con su razón. La ficha SHALL
decir que el agente trae además los de su propia configuración y, donde el agente lo
admite, SHALL ofrecer dejarlos fuera.

Un servidor del proyecto sin aceptar SHALL mostrarse como tal, y revisarlo SHALL
enseñar el comando entero que el agente ejecutaría, los nombres de las variables que
recibiría y de qué archivo viene, antes de ofrecer aceptarlo. Aceptar SHALL exigir
ese gesto y NO SHALL ocurrir por abrir el proyecto ni por arrancar una sesión.

WHERE la sesión puede añadir skills, una segunda ficha SHALL listar las que el agente
cargará por su cuenta, sin interruptor, y las que se pueden añadir, con uno. WHERE la
sesión lleva un perfil de Forge, o el agente no ofrece un canal oficial, la ficha
SHALL decirlo en lugar de ofrecer interruptores.

#### Scenario: La ficha dice cuántos servidores lleva la sesión

- **WHERE** hay tres servidores declarados y la configuración no entrega uno
- **WHEN** la persona elige esa configuración en el compositor
- **THEN** la ficha SHALL decir que la sesión lleva dos de tres

#### Scenario: Apagar un servidor en el compositor lo deja fuera de esa sesión

- **WHEN** la persona apaga un servidor en la ficha y envía la instrucción
- **THEN** la sesión SHALL arrancar sin ese servidor
- **AND** una sesión nueva posterior SHALL volver a partir de la configuración

#### Scenario: Un servidor sin aceptar se revisa con su comando a la vista

- **WHEN** la persona revisa un servidor que declara el proyecto
- **THEN** SHALL ver el comando entero y los nombres de las variables que recibiría
- **AND** el servidor SHALL seguir sin aceptar hasta que lo acepte

#### Scenario: Cerrar la revisión no acepta

- **WHEN** la persona abre la revisión de un servidor y la cierra sin aceptar
- **THEN** el servidor SHALL seguir sin aceptar y apagado

#### Scenario: Con perfil de Forge la ficha de skills dice quién las fija

- **WHEN** la persona elige un perfil de Forge en el compositor
- **THEN** la ficha de skills NO SHALL ofrecer interruptores
- **AND** SHALL decir que las skills las fija el perfil

#### Scenario: Las skills que carga el agente se ven sin interruptor

- **WHERE** el proyecto tiene una skill en la carpeta que el agente documenta
- **WHEN** se abre la ficha de skills
- **THEN** esa skill SHALL listarse como cargada por el agente, sin interruptor

### Requirement: La pestaña Sesión dice con qué corre la conversación

La pestaña «Sesión» del panel lateral SHALL mostrar, en este orden: el agente con su
versión y la configuración con su acceso; el modelo, el esfuerzo y la autonomía; los
servidores MCP; las skills; el perfil de Forge; y las reglas del harness que rigen,
con el origen de cada una. Una configuración de clave de API SHALL decir con palabras
que cobra por uso.

Cada servidor SHALL mostrar su origen y su estado al arrancar, y cada skill, su
origen y si el agente la anunció. WHERE el agente todavía no anunció nada, la pestaña
SHALL decirlo y NO SHALL mostrar estados. WHERE el agente no informa, SHALL decirlo.
Los estados SHALL decirse con palabra y forma, nunca solo con color.

#### Scenario: Cada servidor muestra su origen y su estado

- **WHERE** el agente anunció un servidor conectado y otro que no conectó
- **WHEN** se abre la pestaña «Sesión»
- **THEN** cada uno SHALL mostrar su origen y su estado con palabras

#### Scenario: Antes del primer mensaje la pestaña dice que aún no se sabe

- **WHERE** el agente no ha contestado al primer mensaje
- **WHEN** se abre la pestaña «Sesión»
- **THEN** SHALL listar lo que se le entregó
- **AND** SHALL decir que se sabrá qué cargó cuando conteste

#### Scenario: La sesión de clave dice que cobra por uso en la pestaña

- **WHEN** se abre la pestaña «Sesión» de una conversación con una configuración de
  clave de API
- **THEN** la configuración SHALL mostrarse con las palabras que dicen que cobra por uso

#### Scenario: Un servidor propio del agente se distingue de los entregados

- **WHEN** el agente anuncia un servidor que Meltemi no le entregó
- **THEN** la pestaña SHALL mostrarlo como del agente

#### Scenario: Las reglas que rigen se leen con su origen

- **WHEN** se abre la pestaña «Sesión»
- **THEN** cada regla del harness SHALL mostrarse con el ámbito del que viene

### Requirement: Lo que exige retomar se dice antes de cambiarlo

Cada control de la pestaña «Sesión» SHALL decir cuándo rige lo que cambia. Un cambio
de servidores MCP o de skills con la sesión viva SHALL quedar a la vista como
pendiente, con cuántos son, y SHALL poder deshacerse. La pestaña SHALL ofrecer pausar
la conversación para aplicarlo y NO SHALL pausar ni reiniciar nada sin ese gesto.
Pedido con un turno en curso, SHALL decir por qué no puede y NO SHALL interrumpirlo.
WHERE el agente no puede cargar la conversación, SHALL decir antes de aplicar que
continuará con un informe. El agente, la configuración y el perfil de Forge SHALL
mostrarse sin control, con la razón.

Los interruptores SHALL operarse con el teclado, SHALL anunciar su nombre y su
estado, y la franja de cambios pendientes NO SHALL mover lo que hay bajo el cursor.

#### Scenario: Un cambio de servidores queda pendiente y se dice

- **WHILE** la sesión está viva
- **WHEN** la persona enciende un servidor en la pestaña «Sesión»
- **THEN** la pestaña SHALL decir que hay un cambio que rige al retomar
- **AND** el servidor NO SHALL mostrarse como conectado

#### Scenario: Pausar para aplicar no interrumpe un turno

- **WHILE** hay un turno en curso
- **WHEN** la persona pide pausar para aplicar
- **THEN** el turno SHALL continuar
- **AND** la pestaña SHALL decir que hay un turno en curso

#### Scenario: Deshacer devuelve lo pendiente a lo que corre

- **WHEN** la persona deshace los cambios pendientes
- **THEN** los interruptores SHALL volver a lo que la sesión lleva
- **AND** la franja de pendientes SHALL desaparecer

#### Scenario: Sin carga de conversación se dice que aplicar empieza de nuevo

- **WHERE** el agente no puede cargar la conversación
- **WHEN** hay cambios pendientes
- **THEN** la pestaña SHALL decir que al aplicar el agente empieza de nuevo con un
  informe

#### Scenario: El agente y la configuración no llevan control

- **WHEN** se abre la pestaña «Sesión»
- **THEN** el agente y la configuración SHALL mostrarse sin control
- **AND** SHALL decir que no se cambian en una conversación abierta

#### Scenario: Un interruptor dice su estado sin depender del color

- **WHEN** un lector de pantalla enfoca el interruptor de un servidor
- **THEN** SHALL anunciar el nombre del servidor y si está encendido o apagado
