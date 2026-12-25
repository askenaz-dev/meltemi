<!-- SPDX-License-Identifier: Apache-2.0 -->

# Agentes: qué instalar, cómo se detectan y cómo configurarlos

[English](../agentes.md)

Meltemi no distribuye agentes ni lo hará: controla los binarios oficiales que ya tienes,
con la autenticación que cada uno gestiona por su cuenta (constitución §2, «juego limpio»).
Esta página explica, para cada agente, **qué instalar**, **qué busca Meltemi** y **qué hacer
cuando la vista Flota indica que falta algo**.

Empieza con `meltemi fleet`. Un resultado `ready` significa que se encontraron las capas
ejecutables necesarias; no inicia sesión en el agente ni demuestra que el modelo seleccionado
esté disponible.

## Las dos capas de un agente de nivel 2

Meltemi controla los agentes mediante Agent Client Protocol (ACP). Algunas CLI hablan ACP
por sí mismas (**nivel 1**); otras se controlan mediante un **adaptador** ACP (**nivel 2**).
Una entrada de nivel 2 tiene dos capas, y ambas deben estar presentes:

| Capa      | Qué es                                             | Quién se autentica           |
| --------- | -------------------------------------------------- | ---------------------------- |
| `cli`     | La CLI oficial del proveedor, tal como la instalas | La CLI, con tu propia cuenta |
| `adapter` | El puente ACP que Meltemi inicia                   | Nadie: delega en la CLI      |

Por eso, que la CLI del proveedor esté instalada pero la Flota diga que no se detecta no es
un error: el punto de control es el adaptador. La vista Flota indica qué capa falta y qué
hacer; **Meltemi nunca ejecuta un instalador por ti** (constitución §3: sin efectos externos
silenciosos).

### La capa del adaptador viene con Meltemi

En las entradas de nivel 2 del catálogo, el adaptador es **propio de Meltemi** y viene en
sus instaladores, junto al daemon. No tienes que instalar nada más para esa capa ni interviene
un paquete de terceros: instala Meltemi, instala la CLI oficial del proveedor y la entrada
queda `ready`.

Estos adaptadores controlan el binario oficial del proveedor como subproceso y nada más.
No enlazan un cliente HTTP ni una pila TLS, no escuchan en ningún puerto y nunca leen,
guardan ni reenvían tus credenciales: la CLI oficial se autentica sola, tal como cuando la
ejecutas manualmente (constitución §2).

Si la Flota informa de que falta esa capa, la instalación de Meltemi está incompleta:
**reinstala o repara Meltemi**. No se indica un comando de gestor de paquetes para ella
porque no hay un paquete que instalar, y Meltemi no inventará uno.

La detección informa de dónde encontró cada capa, para que puedas saber de dónde salió un
binario que no instalaste. En las interfaces verás `empaquetado con Meltemi` junto a un
binario de control encontrado al lado del daemon.

Estos son los estados combinados que puedes ver:

| Estado            | Significado                                                                                                    |
| ----------------- | -------------------------------------------------------------------------------------------------------------- |
| `ready`           | El punto de control está presente, y también la CLI oficial cuando la entrada declara una                      |
| `adapter_missing` | La CLI oficial está instalada, pero el adaptador ACP no. Si viene con Meltemi, reinstala o repara Meltemi      |
| `cli_missing`     | El adaptador está instalado, pero la CLI oficial no                                                            |
| `not_detected`    | No se encontró ninguna de las dos capas                                                                        |
| `not_launchable`  | Hay algo instalado, pero sólo como un script intermediario que no se puede iniciar; consulta Windows más abajo |

## Niveles de integración

| Nivel | Mecanismo                                 | Qué ofrece                                                                                       |
| ----- | ----------------------------------------- | ------------------------------------------------------------------------------------------------ |
| 1     | ACP nativo por stdio                      | Sesiones, eventos y solicitudes de permiso que el agente expone mediante ACP                     |
| 2     | Adaptador ACP                             | Funciones del agente expuestas mediante un adaptador; consulta las restricciones de cada entrada |
| 3     | Modo sin interfaz con salida estructurada | Figura en el catálogo, pero esta versión no lo inicia (`level_not_pilotable`)                    |
| 4     | Sólo artefactos                           | Proyección de contexto: el agente lee tus especificaciones del repositorio                       |

El nivel describe la integración configurada. No garantiza que cada herramienta que usa un
agente pida permiso a Meltemi. Lee las restricciones de la entrada y revisa la sesión efectiva.

## El catálogo

### gemini-cli — Gemini CLI

- Nivel 1 (ACP nativo). Paso de MCP: sí.
- Meltemi busca: `gemini`
- Instalación: consulta la documentación del proveedor.

### copilot-cli — GitHub Copilot CLI

- Nivel 1 (ACP nativo).
- Meltemi busca: `copilot`

### cursor-cli — Cursor CLI

- Nivel 1 (ACP nativo).
- Meltemi busca: `agent`

### kiro-cli — Kiro CLI

- Nivel 1 (ACP nativo).
- Meltemi busca: `kiro-cli`

### kilo-code — Kilo Code

- Nivel 1 (ACP nativo).
- Meltemi busca: `kilo`

### opencode — OpenCode

- Nivel 1 (ACP nativo), iniciado como `opencode acp`.
- Meltemi busca: `opencode`
- **Se inicia configurado para preguntar.** Por sí solo, OpenCode edita archivos, ejecuta
  comandos y accede a la red sin preguntar; lo que no pregunta nunca llega al proxy de
  permisos. Meltemi lo inicia con `OPENCODE_CONFIG_CONTENT` establecido en una configuración
  en línea que pone `edit`, `bash`, `webfetch`, `websearch`, `task` y `external_directory`
  en `ask`, para que cada una de esas acciones te llegue como solicitud de permiso.
  Leer, buscar y listar dentro del proyecto sigue sin preguntar: no cambia nada ni sale
  del equipo.
- Si ya estableces `OPENCODE_CONFIG_CONTENT` en tu entorno o en el `env` de un perfil,
  tu valor tiene prioridad y Meltemi no le añade nada. Para mantener OpenCode bajo control,
  añade esto a tu propio valor:

  ```json
  {"permission":{"edit":"ask","bash":"ask","webfetch":"ask","websearch":"ask","task":"ask","external_directory":"ask"}}
  ```

  Un `agent.command` literal tampoco recibe esta configuración: se inicia exactamente
  lo que escribiste.

- Tu propio modelo, ya esté en tu equipo, tras un único endpoint para varios proveedores
  o a través de un agregador, se configura en el propio OpenCode: las recetas verificadas
  y sus perfiles están en [la guía de modelos locales](local-models.md).

### claude-code — Claude Code

- Nivel 2 (adaptador ACP propio de Meltemi). Paso de MCP: sí.
- Capas: CLI oficial `claude`, adaptador `meltemi-claude-acp`
- Instalar la CLI: `npm i -g @anthropic-ai/claude-code`
- El adaptador no requiere instalación adicional: `meltemi-claude-acp` viene en los
  instaladores de Meltemi, junto al daemon. Si falta, reinstala o repara Meltemi.
- **Estado legal declarado: zona gris.** El adaptador de Meltemi controla la CLI oficial
  con la sesión que ya iniciaste: la vía segura, nunca el SDK de agentes del proveedor.
  Sigue en zona gris porque el proveedor no ha publicado una postura sobre la orquestación
  de esa CLI por terceros; si aparece, la nota la citará. Meltemi muestra esta nota en la
  vista Flota.
- Reglas de permisos: cada solicitud lleva la entrada de la herramienta y el archivo
  que nombra, por lo que una regla por comando o por ruta la resuelve sin preguntarte.
  Una regla que permite un comando no permite otro comando encadenado, conectado por
  una tubería o redirigido después de él; ese otro sigue preguntando.
- Claude Code protege por su cuenta algunas rutas, como `.claude/`, y pregunta una segunda
  vez por una llamada que ya permitiste. El adaptador contesta esa segunda pregunta con tu
  decisión cuando la llamada, la herramienta y sus argumentos son los mismos; si algo
  difiere, se te pregunta.
- Herramientas internas: `ToolSearch` y `EnterPlanMode`, medidas con Claude Code 2.1.336. Solo
  organizan el trabajo de la propia CLI, así que fuera de `manual` pasan sin preguntar y la
  conversación lo dice. El adaptador declara interna una herramienta solo por su nombre exacto y
  solo con los argumentos con que se midió: `ToolSearch` con un `query` de nombres de herramientas
  o palabras sueltas y, como mucho, `max_results`; `EnterPlanMode` sin ninguno. Todo lo demás
  pregunta como antes: una herramienta de un servidor MCP, se llame como se llame; `ExitPlanMode`,
  que presenta un plan para aprobar; `Agent`, `Skill` y `AskUserQuestion`; y cualquier herramienta
  que añada una versión posterior de la CLI. El adaptador sigue relevando cada llamada al proxy de
  permisos y no contesta ninguna por su cuenta. Consulta
  [cuánto decide una sesión por su cuenta](sesion-libre.md).
- Controles por sesión mediante argumento de inicio: `model` y `effort`. Puedes elegir uno o ambos al abrir Claude Code.

### codex-cli — Codex CLI

- Nivel 2 (adaptador ACP propio de Meltemi).
- Capas: CLI oficial `codex`, adaptador `meltemi-codex-acp`
- Instalar la CLI: `npm i -g @openai/codex`
- El adaptador no requiere instalación adicional: `meltemi-codex-acp` viene en los
  instaladores de Meltemi, junto al daemon. Si falta, reinstala o repara Meltemi.
- Estado legal declarado: tolerado. El adaptador controla el modo app-server documentado
  de la propia CLI, publicado por el proveedor para clientes de terceros, y la CLI se
  autentica sola.
- Versión mínima de la CLI: **0.156.1**, la versión con la que se verificó el adaptador.
  Una CLI anterior se rechaza y se indica actualizar a 0.156.1 o posterior
  (`npm i -g @openai/codex`). Con una versión más nueva, inferior a 1.0.0, la sesión se abre
  e informa antes del primer turno de que usa una versión posterior a la verificada; la
  Flota muestra la versión con la que se comprobó el nivel verificado. Desde 1.0.0 en
  adelante, la sesión se rechaza hasta actualizar Meltemi.
- La condición que pide Meltemi: en cada hilo, política de aprobación `untrusted`,
  entorno aislado `read-only` sin red y todas las aprobaciones enviadas al proxy de
  permisos de Meltemi. Si Codex responde con cualquier otra configuración, porque su
  propio `config.toml`, un perfil o un archivo de requisitos administrados la sustituye,
  la sesión se rechaza y el mensaje de solución nombra esos ajustes. También se rechaza
  un Codex con el control remoto activado: otro cliente podría responder a sus aprobaciones.
- Lo que esa condición no cubre, y que la sesión explica al abrirse: los comandos que
  Codex considera de sólo lectura, que ejecuta en su entorno aislado de sólo lectura;
  la búsqueda web del propio proveedor; y las llamadas a servidores MCP de la configuración
  de Codex que éste no somete a aprobación. La sesión nombra cada uno de esos servidores
  cuando Codex lo inicia.
- Reglas de permisos: una aprobación lleva el comando o los archivos de un cambio, tal
  como los mostró la sesión, para que una regla por comando o por ruta la resuelva. Un
  cambio de varios archivos se decide para todos o para ninguno. Un acceso a la red o una
  entrada a una terminal en ejecución no lleva el comando: esas acciones te preguntan.
- El nombre que usa Meltemi: el adaptador se presenta ante la CLI como `meltemi-codex-acp`,
  y la CLI informa de ese nombre al backend del proveedor como `originator` de sus
  solicitudes. Meltemi nunca se presenta como uno de los clientes del proveedor. La CLI
  etiqueta los hilos que abre con un `source` que ella misma elige; Meltemi no lo establece.
- Controles por sesión mediante argumentos de inicio: `model`, `effort`; consulta
  [modelo y esfuerzo por sesión](#modelo-y-esfuerzo-por-sesión).

### aider — Aider

- Nivel 3 (modo sin interfaz con salida estructurada), no iniciado por esta versión
  (`level_not_pilotable`).
- Meltemi busca: `aider`

### antigravity — Antigravity

- Nivel 4 (sólo artefactos): Meltemi proyecta tu contexto en `AGENTS.md` y el agente lo
  lee. No se controla ningún proceso.
- Meltemi busca: `agy`

## Límites de la verificación

El catálogo describe la integración que inicia Meltemi. No es una prueba en vivo del servicio,
la cuenta ni el modelo actuales del proveedor. Ejecuta la CLI oficial en el mismo proyecto si
fallan la autenticación, la cuota o la selección de modelo; después vuelve a abrir la Flota y
prueba una sesión pequeña.

Las pruebas de Meltemi cubren sus propios adaptadores y el comportamiento del protocolo. Las
ejecuciones registradas con agentes reales son evidencia histórica, no una garantía sobre una
CLI más nueva. La configuración de permisos que Meltemi añade a OpenCode aún no se ha comprobado
en una ejecución manual en vivo; verifica sus permisos efectivos antes de confiarle cambios.
Un agente que no envía una solicitud de permiso no puede ser detenido en ese punto por el
proxy de aprobaciones de Meltemi.

El modo que [deja de preguntar](sesion-libre.md#trabajar-sin-preguntas) contesta las peticiones que
un agente envía. No apaga las salvaguardas del propio agente ni ve lo que un agente hace sin pedir
permiso. Codex conserva su caja de arena: un comando que la caja rehúsa puede volver como una
petición para ejecutarlo fuera de ella, y el modo concede esa petición como cualquier otra. Cómo se
componen las dos cosas aún no se ha medido con una sesión real.

## Trabajar con varios agentes en el escritorio

Abre una conversación, abre **Sesión** en [su panel](sesion-libre.md#el-panel-de-la-sesión) y
pulsa **Añadir agente**. Cada agente trabaja en la misma carpeta con instrucciones, historial y
permisos propios. Coordina las ediciones sobre los mismos archivos. La pestaña **Tareas** lista
los agentes del trabajo, también los que están en pausa, y abre cada conversación. Cada
participante es una conversación, la hayas retomado las veces que sea: el escritorio guarda
juntos sus identificadores en el estado de la interfaz, y un grupo guardado con el
identificador de un tramo anterior abre su conversación. **Pausar** cierra el proceso del
agente elegido; la conversación queda y se retoma al escribir.

**Cambiar configuración** abre otra conversación con los ajustes editables. Escribe el contexto
que quieras compartir. Claude Code recibe modelo y esfuerzo al arrancar (comprobado con
2.1.336). Con Codex, entre turnos puedes elegir los modelos y niveles de esfuerzo que
devuelva el CLI. La elección rige desde el próximo turno y puede afectar a la caché y al
costo. Si el modelo actual queda fuera de la lista, puede seguir activo sin ofrecer
un selector de esfuerzo.

## Cómo continúa una conversación en pausa

Lo que hace escribir en una conversación en pausa depende de lo que puede su agente, y Meltemi lo
dice antes de enviar (consulta [sesiones libres](sesion-libre.md)):

| El agente | Escribir en una pausa |
|---|---|
| Anuncia carga de sesiones, y un tramo de la conversación abrió una sesión suya | Retoma: el agente carga su propia sesión y recuerda |
| Nunca llegó a abrir una sesión | Lo intenta de nuevo, como la primera vez |
| No anuncia carga de sesiones, o rehusó cargarla | Continúa con un informe: una sesión nueva del mismo agente, a la que se cuenta lo hecho |

Claude Code anuncia carga de sesiones. El adaptador de Codex todavía no, así que una conversación
con Codex continúa con un informe hasta que lo haga. Una sesión que abrió un flujo del método se
continúa desde su flujo. Meltemi guarda el identificador de la sesión del agente en cuanto el agente
contesta, así que una conversación se puede retomar tras un turno fallido, una caída o un reinicio
del daemon. El modelo y el esfuerzo se vuelven a pedir al agente al abrir un tramo, y las reglas
hechas para la conversación siguen rigiendo mientras el daemon siga vivo.

## Modelo y esfuerzo por sesión

Una sesión puede pedir un modelo y un esfuerzo: con `--model` y `--effort` en `meltemi session`,
los controles de modelo y esfuerzo del compositor de escritorio, o `model` y `effort` en una
configuración escrita a mano. Meltemi no mantiene un catálogo de modelos (constitución §5): los nombres
son los del proveedor y cada uno llega al agente por la vía que éste admite.

1. **Un argumento de inicio que declara su entrada.** El campo `levers` del catálogo enumera
   lo que el adaptador de una entrada lee del entorno que Meltemi prepara para él:
   `meltemi-codex-acp` y `meltemi-claude-acp` aceptan `model` y `effort`. El daemon transmite el valor sin modificar. El adaptador de Codex comprueba el esfuerzo solicitado cuando el CLI anuncia niveles para el modelo elegido. Un
   control que la entrada no declara se rechaza antes de crear nada (error 2006), indicando
   el agente y el control.
2. **La opción que anuncia el agente.** Una entrada que no declara controles, es decir,
   todo agente ACP nativo y cualquier `agent.command` literal, se llame como se llame su
   binario, los recibe mediante las opciones que anuncia al abrir la sesión: la única
   opción de categoría `model` para el modelo y la única de categoría `thought_level`
   para el esfuerzo. Meltemi establece primero el modelo y después el esfuerzo entre las
   opciones que deja disponibles ese modelo, todo **antes del primer prompt**. Sólo envía
   el prompt si la última respuesta del agente mantiene exactamente lo solicitado y no
   cambió su modo.
3. **En cualquier otro caso se rechaza y no se envía ningún prompt.** Si no hay ninguna
   opción de esa categoría o hay más de una; si el valor no figura entre los anunciados
   (un interruptor sólo acepta `true` o `false`, los valores del propio agente); si la
   respuesta conserva otro valor o cambia el modo; o si no hay respuesta en el plazo de
   `[sessions] lever-wait` segundos (30 por defecto). La sesión termina como `lever_refused`,
   el comando devuelve el error 2007 con el control, lo solicitado, el motivo y lo que el
   agente anunció o dejó seleccionado, hasta veinte valores e indicando cuántos más hay.
   Todas las interfaces lo explican con palabras. Un prompt contiene tu repositorio, por
   lo que sólo se envía al modelo que elegiste.

Cancelar mientras se establece un control termina la sesión sin enviar un prompt. El historial
enumera lo que gobernó la sesión, y un control rechazado nunca figura como el modelo con el
que se ejecutó. `propose`, `explore`, `plan`, `constitution`, `dispatch` e `implement` aplican
los controles de una configuración del mismo modo, antes de crear nada.

La categoría es la clave de forma deliberada: ACP la presenta como dato de interfaz, pero
ningún otro dato permite distinguir «el modelo» sin adivinar por identificador o por valor.
Un agente que anuncia su selector sin categoría, o bajo dos categorías, se rechaza y se
muestran las opciones que anunció; establece la que quieras por su identificador en una
sesión activa con `meltemi set-option <session> <option-id> <value>`.

El tiempo que puede tardar el agente en responder a cada control se configura con `lever-wait`,
en segundos, dentro de `[sessions]` en el `.meltemi/config.toml` del proyecto o en tu
configuración de usuario; el mínimo que acepta es un segundo.

## Dónde busca la detección

Para cada capa, en este orden:

1. Cada directorio de `PATH`, por nombre de binario.
2. Las rutas candidatas conocidas de la entrada (`~/` se expande a tu directorio personal).
3. Para una capa que viene con Meltemi, el directorio del daemon en ejecución.

El orden es relevante: una copia que instalaste tiene prioridad sobre la que venía incluida.
Si compilas un adaptador de este repositorio y lo pones en tu `PATH`, Meltemi ejecuta ése y
la Flota te lo indica, para que no tengas que adivinar entre dos archivos con el mismo nombre.

No se ejecuta nada para detectarlo: la detección sólo consulta el sistema de archivos y se
repite en cada `fleet/list`, por lo que basta con instalar un agente y actualizar la vista.

### Windows

Los instaladores incluyen archivos `.exe`; los scripts intermediarios de npm y nvm son
`.cmd`, a veces `.bat`, y ésas son las extensiones que se pueden iniciar. A menudo también
existen como `.ps1`, que el sistema operativo **no puede iniciar directamente**: Meltemi
informa de un hallazgo que sólo contiene `.ps1` como evidencia de instalación con estado
`not_launchable`, en lugar de enviar al lanzador una ruta que fallará.

Si tu agente muestra `not_launchable`, reinstálalo para que esté presente su script
intermediario ejecutable; una instalación global de npm normalmente incluye ambos.

#### Finalizar un agente

Meltemi inicia los agentes dentro de un ámbito de procesos. Cancelar una sesión termina el
agente iniciado y sus procesos hijos. En Windows esto incluye el script `.cmd` y el proceso
que inicia; si no se puede establecer el ámbito de procesos, se rechaza el inicio.

Usa el control de cancelación de sesiones de Meltemi en lugar de cerrar un proceso hijo
arbitrario. Una conexión perdida y una sesión cancelada son estados diferentes; revisa el
resultado y el registro de la sesión.

### macOS y Linux

Una capa cuenta como encontrada cuando el archivo existe y tiene un bit de ejecución.

Si un agente que instalaste aparece como no detectado:

1. Comprueba que su directorio esté en el `PATH` del proceso que inició el daemon. Una
   configuración de shell que sólo exporta `PATH` en shells interactivos es la causa más
   habitual. `meltemi status` informa del endpoint del daemon; éste hereda el entorno de
   quien lo inició.
2. Comprueba el bit de ejecución: `ls -l $(command -v <binary>)`. Un archivo sin él se
   informa como no detectado, no como averiado.
3. Si la herramienta está fuera de `PATH`, por ejemplo en un gestor de versiones o en una
   instalación por proyecto, indícala explícitamente con `agent.command` en la configuración
   del proyecto en lugar de mover archivos.
4. Los enlaces simbólicos se siguen, por lo que un enlace al directorio de scripts
   intermediarios de un gestor de versiones funciona igual que un binario real.

## Lead Agent

En el compositor del IDE, abre un proyecto Git y selecciona **Lead Agent**.
Elige una configuración de Claude Code para coordinar y nombra las configuraciones
de Claude Code o Codex que deban trabajar. El compositor lista los coordinadores activos.
La pestaña **Tareas** del panel de la sesión muestra las preguntas, los permisos
pendientes y cada trabajador con su estado, su agente, su rama y su resultado.
Abre la sesión de cada uno y permite detener a un trabajador, o al coordinador
con su equipo. La cabecera de la sesión cuenta lo que sigue en marcha y lleva a
la pestaña. En la TUI, usa las flechas izquierda y derecha para elegir
un trabajador y Enter para abrirlo.

En la configuración de usuario, `[lead]` admite
`depth = 1` (hasta 3), `parallel = 2` (hasta 8 por coordinador) y
`attempts = 3` (hasta 8 por tarea). Los trabajadores de Claude Code pueden
subdelegar dentro de la profundidad configurada. Puedes indicar al coordinador
un cambio, una tarea de `tasks.md` y requisitos opcionales de la forma
`capacidad/requisito`. El commit conserva esas referencias.

Para preparar worktrees, declara `[worktree-setup]` en
`.meltemi/config.toml` y registra el cambio con Git. Los campos
`command` y `copy` son listas de argumentos y de rutas ignoradas por Git,
respectivamente. Revisa y autoriza el plan en **Preparación de worktrees** o usa
`meltemi lead setup <proyecto>` para ver el comando, las rutas y la huella.
La aprobación se vincula al commit. La preparación registra sus etapas y
el código de salida ante un fallo.

Usa `meltemi lead list`, `meltemi lead status <proyecto> <sesión>` o
`meltemi lead stop <proyecto> <sesión>` desde la terminal.

## Varias configuraciones de un agente

Una **configuración** es aquello con lo que una sesión ejecuta un agente: la carpeta donde
su CLI inició sesión. Todo agente instalado tiene una que nadie creó, la **predeterminada**:
la carpeta que su CLI usa cuando no se le indica otra. Añades otra para usar el mismo agente
con otra cuenta: la del trabajo, una personal.

La Flota las muestra como un árbol. Cada agente instalado es una fila y debajo van sus
configuraciones, empezando por la predeterminada. Los agentes sin instalar se reúnen al
final, plegados, cada uno con la forma de instalarlo. `meltemi fleet` y la vista Flota del
shell interactivo dibujan el mismo árbol en texto.

### Desde Meltemi (recomendado)

Cuando el catálogo declara la **variable de contexto de autenticación** de una entrada,
añadir una configuración es una sola acción desde cualquier interfaz:

```
meltemi link claude-code Cuenta del trabajo
```

También puedes usar **Flota → Añadir configuración** en la fila del agente o el comando
`link` del shell interactivo. El nombre es tuyo: admite mayúsculas, espacios y tildes. De él
Meltemi deriva un **identificador** —minúsculas, cifras y guiones; aquí,
`cuenta-del-trabajo`—, que nombra la carpeta y es lo que usan una sesión y un guion. Todas
las interfaces lo muestran antes de crear nada: el escritorio bajo el campo del nombre, el
shell en su campo de captura y el CLI con `--dry-run`. Con `--id` un guion fija el
identificador.

Al añadirla se escribe un perfil de inicio cuyo entorno fija esa variable en un directorio
nuevo y vacío dentro del directorio de datos de Meltemi, y la respuesta trae el **comando
para iniciar sesión**, que ejecutas una vez. El binario oficial del proveedor se autentica
allí por sí mismo; Meltemi nunca ejecuta el inicio de sesión, nunca lee el directorio y nunca
lo borra: quitar una configuración lo deja allí, con su nombre.

Cambiar el nombre cambia el nombre y nada más:

```
meltemi rename cuenta-del-trabajo Cliente A
```

El identificador sigue siendo `cuenta-del-trabajo`, y la carpeta donde el CLI inició sesión
no se mueve. Las sesiones guardan el identificador, así que las que ya corrieron muestran el
nombre nuevo.

Las variables son datos del catálogo, verificados con las CLI reales:

| Entrada       | Variable            | Comando para iniciar sesión    | Verificación                                                                                             |
| ------------- | ------------------- | ------------------------------ | -------------------------------------------------------------------------------------------------------- |
| `claude-code` | `CLAUDE_CONFIG_DIR` | `claude auth login --claudeai` | 2026-08-08: un contexto vacío informa de que no hay sesión, mientras el predeterminado sigue autenticado |
| `codex-cli`   | `CODEX_HOME`        | `codex login`                  | 2026-08-08, misma comprobación                                                                           |

Las configuraciones creadas desde Meltemi viven en `subscriptions.toml`, junto a tu
`config.toml`. Se gestionan automáticamente y se cargan primero, por lo que una escrita a
mano con el mismo identificador **tiene prioridad**, y ni `rename` ni `unlink` tocan una
escrita a mano: la Flota dice que está escrita a mano y nombra su archivo. Dos
configuraciones de un agente no pueden llamarse igual, sin distinguir mayúsculas. Si dos
resuelven al mismo contexto, se informa explícitamente: es una misma cuenta con dos nombres.

### A mano

Cuando el catálogo no declara la variable de un agente, **Añadir configuración** pide la
variable de directorio que documenta su proveedor. Meltemi crea un directorio de contexto y
muestra el comando de shell para elegirlo. Inicia sesión desde esa terminal con el CLI del
proveedor. Hace falta un proveedor que admita un directorio de autenticación aparte, y solo
el escritorio pide la variable: desde una terminal, escribe tú la configuración.

Una configuración también se puede escribir en un archivo, como perfil de inicio. Permite
usar varias cuentas del mismo proveedor, como dos cuentas de Claude, una laboral y otra
personal, redirigiendo el **contexto de autenticación** del binario oficial. Meltemi nunca
lee, guarda ni reenvía credenciales; el binario se autentica con el contexto que recibe.

En `.meltemi/config.toml`:

```toml
[[fleet.profile]]
name = "claude-personal"
label = "Personal"
agent = "claude-code"
env = { CLAUDE_CONFIG_DIR = "${CLAUDE_PERSONAL_DIR}" }

[[fleet.profile]]
name = "claude-work"
label = "Cuenta del trabajo"
agent = "claude-code"
env = { CLAUDE_CONFIG_DIR = "${CLAUDE_WORK_DIR}" }
```

`name` es el identificador y `label`, que es opcional, el nombre que se muestra; sin él, la
configuración se muestra con su identificador. Antes de iniciar el daemon, establece
`CLAUDE_PERSONAL_DIR` y `CLAUDE_WORK_DIR` con las rutas completas de los directorios
separados de configuración del agente. Los valores aceptan referencias `${VAR}` que ocupen
**todo el valor**, resueltas a partir del entorno del daemon al iniciar el agente. Una
referencia incluida dentro de una ruta más larga no se expande. Se rechaza cualquier valor
que parezca un secreto en texto plano.

Estas aparecen en la Flota bajo el agente que inician, marcadas como escritas a mano, y
eliges una por sesión. Así, un proyecto puede ejecutar `claude-personal` y `claude-work` al
mismo tiempo en worktrees separados.

## Declarar un agente que Meltemi no conoce

```toml
[[fleet.custom]]
id = "my-agent"
name = "My Agent"
command = ["/usr/local/bin/my-agent", "acp"]
```

Una entrada personalizada declara que habla ACP: ése es el protocolo que controla el daemon.

## Usar un adaptador ACP de terceros

El catálogo incluye los adaptadores propios de Meltemi y ya no apunta a los de otros autores.
Es un cambio de recomendación, no una prohibición: existen adaptadores ACP de terceros, son
de código abierto y Meltemi controla uno como cualquier otra entrada en cuanto lo declaras.
El daemon no lo trata de forma distinta por ser de otro autor.

Instala el adaptador según las instrucciones de su publicador, decláralo y selecciónalo:

```toml
[[fleet.custom]]
id = "vendor-acp-community"
name = "Vendor ACP (third-party adapter)"
command = ["vendor-acp", "--acp"]

[agent]
id = "vendor-acp-community"
```

Para un uso puntual, `agent.command = ["vendor-acp", "--acp"]` en la configuración del proyecto
fija el comando literal y omite el catálogo por completo.

Antes de hacerlo, considera estos puntos:

- **El estado y la nota pertenecen a la entrada, no a cualquier adaptador.** El estado legal
  que muestra Meltemi para `claude-code` y `codex-cli` describe _la vía que Meltemi distribuye_.
  Un adaptador de terceros es otra vía con sus propios términos, y Meltemi no tiene una nota
  sobre ella: lee su licencia y los términos del proveedor.
- **Algunos adaptadores controlan un SDK de agentes del proveedor en lugar de su binario
  oficial.** Si los términos del proveedor restringen qué clientes pueden usar una
  suscripción de consumo, ésa es la distinción que debes revisar. Los adaptadores propios
  de Meltemi controlan el binario oficial con la sesión que ya iniciaste; por eso el catálogo
  sigue esa vía.
- **Esa capa deja de venir con Meltemi.** Debes seguir sus versiones, actualizaciones y
  cadena de suministro por tu cuenta.

Meltemi tampoco afirma que ningún proveedor apruebe su propia vía: la Flota muestra el estado
y la nota de cada entrada tal como los declara el catálogo. Si un proveedor publica una
postura, la nota se actualizará **con su fuente**, sin suponer una aprobación.

## Cuando algo sigue sin funcionar

- La vista Flota actualiza la detección en cada consulta: instala y vuelve a abrirla.
- El comando exacto que muestra Meltemi es un dato del catálogo; ejecútalo tú mismo.
- Un identificador cuya capa de control falta se rechaza al iniciar, con un diagnóstico
  que nombra la capa, sin cambiar silenciosamente a otro proveedor.
- Los problemas de autenticación pertenecen al binario del agente: Meltemi muestra su
  error literalmente, sin interpretarlo.
