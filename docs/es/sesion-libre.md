<!-- SPDX-License-Identifier: Apache-2.0 -->
# Sesiones libres y permisos

[English](../sesion-libre.md)

Inicia una sesión libre cuando quieras trabajar con un agente en tu proyecto sin crear antes un
cambio ni una especificación. Elige el proyecto y el agente, envía una instrucción y sigue el
trabajo. La sesión usa la misma política de permisos y el mismo registro al que sólo se añaden
entradas que los demás flujos de agentes.

## Empezar desde el escritorio o la terminal

La pantalla inicial del escritorio contiene el compositor. Elige el proyecto y el agente o
perfil de ejecución, conserva el flujo en **Libre**, escribe la instrucción y envíala.
La conversación muestra la sesión, los eventos del agente y las solicitudes de permiso.
Una nueva instrucción se envía a la misma sesión mientras siga disponible; enviarla no cancela
el turno en curso.

```bash
meltemi session "tidy up the error handling in the parser"
meltemi session "same, but on another checkout" /path/to/project
meltemi session "..." --agent codex-cli
```

La CLI espera ese turno y termina con su resultado. Imprime el id de sesión, el punto de
restauración o la razón por la que no está disponible, y un aviso si se denegó algún permiso.
Las sesiones del escritorio pueden esperar más turnos; el comando de CLI no mantiene abierta
esa conversación después de su turno.

En la TUI usa `session` desde la paleta. `direct` envía otra instrucción desde el detalle de la
sesión seleccionada. También puedes usar:

```bash
meltemi direct <session> "add a test for the error case"
meltemi watch <session>
meltemi log <session>
```

Una instrucción puede quedar en cola detrás de un turno activo, o continuar una conversación en
pausa como se explica en [una conversación que continúa](#una-conversación-que-continúa). `watch` sigue el
registro; Ctrl+C deja de seguirlo sin cancelar la sesión. Usa `meltemi cancel <session>` para
cancelarla.

## Dónde trabaja el agente

Una sesión libre trabaja en la **raíz de tu proyecto**, incluidos tus cambios de trabajo.
No crea un árbol de trabajo aislado. Usa [el flujo de tareas SDD](metodo-sdd.md) si necesitas
árboles de trabajo gestionados. Revisa los cambios del agente antes de confirmarlos o descartarlos.

La sesión aparece junto a las demás. El registro conserva prompts, llamadas a herramientas que
el agente comunica, decisiones de permiso y resultados de turnos. Importa también la política del
propio agente: Meltemi sólo decide las peticiones que llegan a su proxy. Consulta [agentes](agentes.md).

## El punto de restauración

Antes del primer turno se toma una instantánea de un repositorio Git que ya tiene historia.
Meltemi muestra su referencia bajo `refs/meltemi/checkpoints/free/` y la lista con
`meltemi checkpoints` en el grupo `free`. Tomarla no mueve tu rama ni modifica el índice de Git.

Un punto de control de sesión libre **no ofrece revertir el árbol completo**. La reversión
habitual se limita a árboles de trabajo gestionados por Meltemi y rechaza la raíz de tu proyecto.
Para recuperar un archivo concreto, inspecciona la instantánea y usa deliberadamente la
restauración por ruta de Git:

```
git restore --source refs/meltemi/checkpoints/free/<session>-<agent> -- <path>
```

Esto reemplaza la ruta elegida. Conserva antes los cambios posteriores que quieras mantener.

La sesión puede iniciarse aunque no haya una instantánea disponible:

| Causa | Qué muestra | Siguiente paso |
|---|---|---|
| La carpeta no es un repositorio Git | `no restore point: this root is not a git repository` | Inicializa Git si quieres un historial de versiones |
| El repositorio no tiene commits | `no restore point: this repository has no history yet` | Crea el primer commit cuando corresponda |

## El panel de la sesión

Una sesión se abre como su conversación, con el compositor debajo. A su lado, cuando lo pides, el
escritorio muestra un panel con pestañas. Ábrelo con el **+** del final de la cabecera de la
sesión, con un acorde, o desde el menú **Ver** o la paleta. Nunca se abre solo, y cada conversación
recuerda las pestañas que tenía.

| Pestaña | Qué muestra | Acorde |
|---|---|---|
| **Cambios** | Los archivos que cambiaron en la carpeta de la sesión desde su punto de restauración | `Ctrl+Mayús+D` |
| **Archivos** | El árbol del proyecto, una búsqueda y un lector que solo lee | `Ctrl+Mayús+F` |
| **Terminal** | Tu propio shell, en la carpeta de la sesión | `` Ctrl+` `` |
| **Registro** | Cada evento de la sesión como se registró, con su cuenta | `Ctrl+Mayús+L` |
| **Tareas** | Lo que corre además del turno: los trabajadores de un coordinador, los otros agentes del trabajo y los mensajes en espera | |
| **Sesión** | **Añadir agente**, **Cambiar perfil**, el perfil de Forge y los detalles de la sesión | |

`Ctrl+Alt+B` muestra y oculta el panel. En macOS usa `Cmd` en lugar de `Ctrl`. Un acorde abre su
pestaña y lleva el foco a ella. Púlsalo otra vez para volver al compositor. La pestaña sigue
abierta, y se cierra con su **x**.

**Cambios** compara la carpeta con la instantánea que Meltemi tomó antes del primer turno. Dice
desde cuándo, e incluye lo que tú cambiaste en la carpeta desde entonces: no se pueden separar.
Cada archivo lleva un signo y una palabra (`A` añadido, `M` modificado, `D` borrado, `R`
renombrado) y sus líneas añadidas y quitadas. Elige un archivo para leer su diff. Desde ahí puedes
abrirlo en tu editor, llevar su ruta al compositor con **Mencionar** o copiarla. No se prepara ni
se confirma nada. La lista se actualiza cuando el agente termina de editar un archivo y cuando
pulsas **Actualizar**. Una orden que el agente ejecuta en una terminal no la actualiza.

Sin punto de restauración no hay diff. La pestaña lista entonces los archivos que el agente
escribió, según el registro, y dice por qué, por ejemplo que la carpeta no es un repositorio Git o
que el repositorio aún no tiene ninguna confirmación. Un diff demasiado grande muestra solo el
principio y lo dice. Un archivo binario, y uno cuyo nombre indica que suele guardar secretos, no
muestran contenido.

En **Archivos**, una ruta de una fila de herramienta de la conversación se abre ahí cuando el
archivo está dentro del proyecto. Para editar, pulsa **Abrir en el Editor** o **Abrir con…**.

La cabecera de la sesión cuenta lo que **Tareas** lista y lleva a ella. Un mensaje que envías con
un turno en curso espera ahí hasta que el turno termina. Todavía no se puede retirar de la cola.

### Tu terminal

**Terminal** abre tu propio shell en la carpeta de la sesión: `pwsh` si está instalado y, si no,
Windows PowerShell, o el shell que nombra `SHELL` en macOS y Linux. Para usar otro, escribe su ruta
completa en **Ajustes › Herramientas › Shell de la terminal**. Un proyecto nunca puede elegirlo por
ti. `` Ctrl+` `` abre la terminal y, pulsado otra vez, te devuelve al compositor. La entrada **Terminal** del
**+** abre otra, hasta cuatro por ventana.

La terminal es tuya, no del agente. Lo que escribes no pasa por los permisos de Meltemi ni queda en
el registro de la sesión, y ni el agente ni el daemon pueden leerla ni escribir en ella. Nada de lo
que muestra se guarda en disco. Para llevar algo a la conversación, selecciónalo y pulsa **Enviar
al compositor**: llega ahí como una cita, y no se envía nada hasta que lo envías tú.

Dentro de la terminal todas las teclas son del shell, Esc y los dígitos incluidos, salvo `` Ctrl+` `` y
`Ctrl+Alt+B`. Copia con `Ctrl+Mayús+C` y pega con `Ctrl+Mayús+V`, o `Cmd+C` y `Cmd+V` en macOS.
Pegar algo con un salto de línea lo muestra antes de escribirlo, porque el shell lo ejecutaría en el
acto. Un programa de la terminal no puede escribir en tu portapapeles. Un enlace se abre en tu
navegador con `Ctrl`+clic, o `Cmd`+clic en macOS.

Ocultar el panel deja el shell corriendo. La **x** de la pestaña termina el shell y lo que lanzó, y
pregunta antes si hay algo en marcha. Cerrar Meltemi con terminales abiertas también pregunta. En
Windows la terminal se lee con un lector de pantalla cuando hay uno en marcha; en macOS y Linux
actívalo en **Ajustes › Herramientas**. El teléfono no tiene terminal.

Arrastra el borde izquierdo del panel para cambiar su ancho, o dale el foco y usa las flechas,
Inicio y Fin. La conversación conserva siempre su ancho mínimo. En una ventana estrecha el panel
se abre sobre la conversación, con el compositor a la vista. **Volver a la conversación** o Esc lo
cierra.

En la terminal, `meltemi changes <sesión>` imprime la misma lista y `--diff` los mismos diffs. En
la interfaz de terminal pulsa `c` dentro de una sesión. En el compañero Android, el **+** de una
sesión abierta ofrece Cambios, Registro y Tareas, cada una a pantalla completa con su forma de
volver. Desde el teléfono puedes detener a un trabajador tras confirmarlo, y nada más en esas
pantallas cambia algo.

## Elegir agente, modelo y esfuerzo

Usa `--agent <id|profile>` o el control de agente del compositor de escritorio. Sin selección,
Meltemi usa el agente configurado en el proyecto; si tampoco hay uno, informa los candidatos
disponibles para que la interfaz permita elegir.

```bash
meltemi session "..." --agent opencode --model anthropic/claude-haiku-4-5
meltemi session "..." --agent codex-cli --model <model> --effort high
```

Los nombres de modelo y esfuerzo pertenecen al proveedor. Meltemi los transmite mediante el
control de ejecución declarado del agente o la opción que éste anuncia al iniciar la sesión.
Un valor no admitido se rechaza antes del primer prompt en lugar de sustituirse en silencio.
Consulta [los controles del agente](agentes.md).

## Cuánto decide una sesión por su cuenta

La autonomía de una sesión es independiente de elegir Libre, Proponer o Explorar. Se elige al
empezar (`--mode manual|semi|autonomous|full` en la CLI) y se cambia con la sesión abierta: en el
compositor del escritorio, en la vista de la sesión en Android, con `m` en la interfaz interactiva
de terminal o con `meltemi autonomy <sesión> manual|semi|autonomous|full|rules`.

| Lo que pide el agente | Pregunta todo (`manual`) | Según tus reglas (sin modo) | Edita solo (`semi`) | Autónomo (`autonomous`) | Sin preguntas (`full`) |
|---|---|---|---|---|---|
| Leer o buscar en el proyecto | pregunta | pasa | pasa | pasa | pasa |
| Una herramienta del agente que solo organiza su propio trabajo | pregunta | pasa | pasa | pasa | pasa |
| Editar en el proyecto | pregunta | pregunta | pasa | pasa | pasa |
| Borrar o mover en el proyecto, con punto de restauración | pregunta | pregunta | pregunta | pasa | pasa |
| Un comando, la red o una herramienta MCP **con** una regla tuya | pregunta | pasa | pasa | pasa | pasa |
| Lo mismo **sin** regla | pregunta | pregunta | pregunta | pregunta | pasa |
| Cualquier cosa fuera del proyecto, sin regla | pregunta | pregunta | pregunta | pregunta | pasa |
| Archivos que gobiernan al agente, sin una regla que los nombre | pregunta | pregunta | pregunta | pregunta | pasa |
| Las reglas, la configuración y los registros de sesión de Meltemi | pregunta | pregunta | pregunta | pregunta | pregunta |
| Una pregunta que el agente te hace | espera | espera | espera | espera | espera |
| Algo que denegaste por escrito | denegado | denegado | denegado | denegado | denegado |

- Un `deny` escrito prevalece en todos los modos.
- Dentro del proyecto significa a donde la ruta lleva de verdad, después de `..` y de los enlaces.
  Una ruta que no se puede resolver no está dentro, y una de otro equipo ni siquiera se abre para
  saberlo.
- **Los archivos que gobiernan al agente** son los que se ejecutan después o cambian lo que puede
  hacer: `.git`, `.claude`, `.codex`, `.cursor`, `.gemini`, `.vscode`, `.idea`, `.husky`, `.cargo`,
  `.devcontainer`, `.mcp.json`, `.npmrc`, `.envrc` y similares, y la constitución y el harness de
  Meltemi. Ninguna regla ni ningún modo concede cambiar `permissions.toml` y `config.toml` de
  Meltemi, la carpeta de tu configuración de usuario, que guarda lo que aceptaste de las reglas de
  cada proyecto, ni la carpeta donde el daemon guarda los registros de tus sesiones.
- Leer pregunta por los archivos que suelen guardar secretos, como `.env`, `.npmrc`, `*.pem` o las
  claves SSH, cuando el agente los nombra, también con un patrón. Una búsqueda por el árbol puede pasar por ellos. Para que
  toda lectura pregunte, escribe `project-reads = "ask"` bajo `[permissions]` en tu configuración o
  en la del proyecto; basta con una.
- **Una herramienta que solo organiza el trabajo del agente** es una de sus herramientas internas:
  buscar qué herramientas tiene, o entrar en el modo en que planifica y no edita. No ejecuta ningún
  comando ni nombra ningún archivo, así que pasa, y la conversación dice «sin preguntar: herramienta
  interna de Claude Code». Cuáles son es una lista corta y cerrada en el adaptador propio de
  Meltemi, [una por agente](agentes.md). Una herramienta que no está en ella pregunta como
  cualquier otra, y también una que está pero trae argumentos que nadie midió, o una palabra que
  nombra algo de la carpeta de tu proyecto. Vale solo cuando al agente lo pilota el adaptador que
  viene con Meltemi: no se toma la palabra de ningún otro agente sobre sus propias herramientas.
  `manual` sigue preguntando, y la pregunta dice que es una herramienta interna. Para que pregunten
  en todos los modos, escribe `internal-tools = "ask"` bajo `[permissions]` en tu configuración o en
  la del proyecto; basta con una, y solo `"allow"` las deja sin preguntar. `meltemi rules <sesión>`
  dice, en su última línea, qué hace una sesión con ellas y por qué.
- Un comando puede escribir en cualquier sitio y Meltemi no interpreta el shell. Por eso un comando
  pregunta, necesita su propia regla o corre con `full`.

### Trabajar sin preguntas

`full` es para una tarea que quieres ver hecha sin interrupciones. Durante el tramo que elijas,
Meltemi contesta por ti las peticiones del agente: pasan los comandos, la red, los archivos fuera
del proyecto y los que gobiernan al agente. Nada se salta: cada llamada sigue llegando al proxy de
permisos y queda en el registro de la sesión como concedida por el modo.

- **Se activa a mano, tras una advertencia.** En el escritorio y en Android es la última entrada de
  la lista de autonomía, y elegirla solo abre la advertencia. Enter nunca lo activa. En el teléfono
  el sí pide una segunda pulsación. En la CLI, `meltemi autonomy <sesión> full` imprime la
  advertencia y pregunta; solo una `y` es un sí. Donde no hay terminal en el que preguntar exige
  `--yes`, y sin él la orden no cambia nada y termina con el código `17`.
- **Tú eliges hasta cuándo.** `--until turn`, el valor por defecto, lo termina con el turno en
  curso, acabe como acabe; lo que esté en cola corre en el modo que tenía la sesión.
  `--until session` dura hasta que salgas del modo o la sesión termine.
- **Nunca es un valor por defecto.** Ningún archivo de configuración, perfil ni receta lo activa,
  una sesión que continúa una conversación arranca sin él, y una calle no arranca con él.
- **Parar lo para.** Cuando interrumpes el turno o cancelas la sesión, el modo deja de conceder en
  ese momento. Si lo pediste para toda la sesión, vuelve en el turno siguiente.
- **Lo que sigue preguntando.** Los archivos de reglas y de configuración de Meltemi, los registros
  del daemon, una ruta que no puede ubicar y una escritura de archivos que no dice de cuáles. Y una
  pregunta que el agente te hace sigue esperándote.
- **Un `deny` escrito sigue denegando.** Un `deny` de comando se prueba al principio de la línea y
  de cada comando encadenado en ella. Un alias, una variable o `sh -c` lo siguen esquivando: un
  `deny` es un cinturón, no una garantía.
- **Sigue concediendo aunque cierres la ventana.** El modo es de la sesión, no de la aplicación.
- **Rinde cuentas.** Al terminar, la conversación dice cuántas llamadas concedió y de qué clase, y
  nombra los archivos que cambian lo que el agente puede hacer: `.claude/settings.json`, un gancho
  de git, una configuración de MCP. Lee esa lista: un archivo escrito ahí se ejecuta después,
  cuando nadie mira.

El punto de restauración deshace lo que cambió dentro del proyecto. No deshace lo que salió de él:
un paquete publicado, un push, un archivo borrado en otro sitio.

## Responder una petición de permiso

Con stdin y stderr conectados a una terminal, la CLI pregunta en stderr y deja stdout disponible
para `--json`. Muestra la herramienta, el título y los datos que informó el agente, además de
las opciones de ese agente:

```
permission requested by session 3f2c9a
  tool     execute
  title    Bash: cargo test
  content  {"command":"cargo test","description":"Run the tests"}
  1 Allow once  (allow once)
  2 Reject  (reject once)
  d deny   Ctrl+C stop the session
```

- Un dígito elige esa opción. Enter no elige nada. Una opción que evita nuevas preguntas del
  agente para peticiones parecidas exige confirmar otra vez con `y`.
- `d` o Esc deniega mediante el rechazo del agente, o cancela si no ofreció un rechazo.
- `s`, cuando se ofrece, aprueba y recuerda una regla hasta que termine la sesión.
- `r`, cuando se ofrece, aprueba y escribe una regla en `.meltemi/permissions.toml` del proyecto,
  que comparte tu equipo. `y` la confirma.
- Ctrl+C cancela la sesión; el comando termina con `13`.

El escritorio y Android preguntan con las mismas cuatro respuestas, en el mismo orden: **Permitir
una vez**, **Permitir en esta sesión**, **Siempre…**, que muestra el archivo antes de escribir, y
**Rechazar**. Enseñan el comando, o las líneas que cambiarían. En el escritorio, los números
contestan solo mientras la pregunta tiene el foco; ↑ desde un compositor vacío te lleva a ella.

## Qué permite una regla

La regla que ofrece el daemon es la misma en todas las superficies. Un comando se recuerda tal como
es, y con una palabra más es otro comando. Editar un archivo recuerda su carpeta para la sesión, y
solo ese archivo para el proyecto. **Siempre…** puede ampliar cualquiera de los dos, y ofrece «todo
lo que empiece por» solo para programas y verbos que dicen lo que hacen, como `cargo test` o
`npm run lint`.

- Una regla rige de inmediato: en las sesiones abiertas a las que alcanza y en las peticiones que
  ya esperan y casan con ella. Una regla tuya vale también en `semi` y `autonomous`.
- En el archivo de reglas, `exact = true` junto a `command-prefix` toma ese comando y ninguna palabra
  más. Sin él, la regla admite también sus argumentos, pero nunca otro comando encadenado,
  canalizado, redirigido o sustituido después. `npm run test` no permite `npm run test-deploy`.
- No se ofrece ninguna para una petición sin comando ni ruta, para una herramienta de clase
  desconocida, como cualquiera de MCP, para `.meltemi/` ni mientras la sesión pregunta todo. Desde el worktree de una tarea solo se ofrece la regla de la sesión.
- `meltemi rules <sesión>` lista lo que rige una sesión abierta y `meltemi forget <sesión>
  <número>` retira una de las suyas. El escritorio hace las dos cosas desde el control de autonomía.
  Una regla escrita en un archivo se edita en su archivo.
- El registro de la sesión guarda quién creó cada regla, cuándo y si se pudo escribir.

Con el «permitir en esta sesión» del propio agente, el agente deja de preguntar y esas llamadas no
llegan a los permisos de Meltemi.

Las teclas escritas antes de poder leer la pregunta, o pegadas juntas, no la responden. Una
petición vencida o resuelta desde otra superficie se retira. En un script o tubería se deniegan
las peticiones sin resolver en vez de esperar entrada. Para trabajo desatendido, configura reglas
explícitas en tu configuración de usuario, o en `.meltemi/permissions.toml` del proyecto y
acéptalas en este equipo.

## Reglas que trae un repositorio

Un proyecto guarda sus reglas en `.meltemi/permissions.toml`, dentro del repositorio, así que las
escribe quien escribe el repositorio. En tu equipo, una regla `allow` de ese archivo rige solo
cuando la aceptas aquí. Un `deny` rige siempre: restringir no necesita el sí de nadie. Tus propias
reglas, en tu configuración, y las reglas de una sesión no necesitan aceptación.

- **Mientras no aceptas una regla, trabajas igual.** La sesión se abre y el agente trabaja; solo
  se pregunta más. Una petición que una regla del proyecto habría concedido lo dice: «Una regla de
  este proyecto lo permitiría. No rige porque no la has aceptado en este equipo.»
- **Una regla se acepta por lo que dice**: su efecto, su herramienta, su prefijo de comando,
  `exact` y su prefijo de ruta, exactamente. Una regla que cambia en cualquiera de ellos es otra
  regla y vuelve a esperar; una que solo se mueve en el archivo, o gana un comentario, no pide
  nada. Una que sale del archivo se olvida la próxima vez que aceptas o dejas.
- **Aceptas lo que viste.** La lista lleva una huella de lo que mostró. Si el archivo cambia entre
  mirar y aceptar, por ejemplo tras un `git pull`, no se acepta nada y se te pide mirar otra vez.
- **La aceptación vive en tu configuración**, en `accepted-rules/`, un archivo por carpeta de
  proyecto. Nunca viaja con el repositorio ni a otro equipo. Mover el proyecto, o abrir otra copia
  suya, vuelve a pedirla; un worktree de tarea usa la aceptación de su proyecto. Ninguna regla ni
  ningún modo concede escribir esa carpeta: un agente que pudiera se aceptaría sus propias reglas.
- **Lo que creas es tuyo.** Una regla que creas desde una petición con **Siempre…** queda aceptada
  en este equipo en el mismo paso. Si la aceptación no se puede guardar, la regla rige en las
  sesiones abiertas y la respuesta dice que la próxima sesión la pedirá.
- **Una regla aceptada del proyecto pesa más que tus reglas para todos los proyectos**, como
  antes: aceptar una que permite lo que tu archivo global deniega levanta ese `deny` en este
  proyecto.

Dónde revisarlas:

- **Escritorio**: Permisos muestra una sección por cada proyecto cuyo archivo trae reglas que
  esperan, y por el proyecto en el que trabajas: las reglas en palabras con su archivo, las que
  esperan con **Aceptar las N**, **Revisar una a una** y **Dejar sin aceptar**, las aceptadas aquí
  con **Retirar**, las restricciones y lo que el archivo ya no tiene. Una regla que no nombra
  comando ni ruta lleva `!`, y aceptarla junto con las demás pide una confirmación que la nombra.
  El menú de autonomía del compositor cuenta las reglas que esperan, y un aviso nombra el proyecto
  que trae reglas que nadie vio todavía. Dejarlas sin aceptar calla ese aviso hasta que haya una
  regla nueva.
- **Terminal**: `reglas del proyecto` (`project rules`) en la paleta las lista con su estado en
  símbolo y palabra (`○ espera`, `✓ aceptada`, `✕ deniega`). `a` acepta las que esperan, tras una
  confirmación; Intro acepta la elegida, `d` la deja y `r` retira una aceptada. En la bandeja, `g`
  lleva a las reglas del proyecto de la petición elegida.
- **CLI**: `meltemi projects rules [raíz]` las numera y termina con la huella.
  `meltemi projects accept <raíz> <huella> [<n>…]` acepta las numeradas, o todas las que esperan;
  con una huella que ya no corresponde no acepta nada y termina con `12`.
  `meltemi projects withdraw <raíz> <n>…` retira una aceptación. `meltemi rules <sesión>` dice
  cuántas esperan.
- **Android**: la petición dice que una regla del proyecto la permitiría y que las reglas se
  aceptan en el equipo. El teléfono decide la petición y no acepta ninguna regla del repositorio.

### Qué ves al actualizar

Las reglas que ya están en los archivos de tus proyectos aparecen sin aceptar, una vez por
proyecto: nada distingue una regla que escribiste de una que llegó con un `git pull`. Mientras no
las aceptas, lo que concedían pregunta. Abre Permisos, o ejecuta `meltemi projects rules` en cada
proyecto, y acepta las que reconoces; una regla que ya no quieres puede quedarse sin aceptar.

## Una conversación que continúa

Lo que dura es la conversación. Cuando el proceso de su agente se detiene —venció la espera, no
había ninguna ventana conectada, la pausaste, Meltemi se cerró o el agente falló—, la conversación
queda **en pausa** y nunca terminada: `‖ en pausa` en el escritorio y en el teléfono, `= en pausa`
en una terminal ASCII, y `▲ falló` cuando la pausa es un fallo. Su historial sigue siendo un solo
hilo, con una línea en cada pausa que dice desde cuándo, por qué y cómo continuó. El compositor
sigue en su sitio.

Escribir en una conversación en pausa la continúa en la misma pestaña, y Meltemi dice qué pasará
antes de enviar:

- **Retomar.** El agente carga su propia sesión y recuerda.
- **Reintentar.** El agente no llegó a arrancar, así que empezar de nuevo no pierde nada.
- **Continuar con un informe.** El agente no puede cargar su sesión, así que una sesión nueva del
  mismo agente empieza con un informe de lo hecho, que Meltemi compone con su propio registro. El
  agente no recuerda: se le cuenta. En el escritorio puedes leer y editar el informe antes de
  enviar, o enviar sin él; en el teléfono y en la terminal se lee y no se edita.

Un mensaje aceptado que nunca se envió dice **no enviada** y por qué, y se puede reenviar o editar
mientras no se haya enviado nada después. Un fallo se dice con palabras según su causa, con el texto
del agente a un gesto. La autonomía del siguiente tramo se elige en la pausa, y subirla pide
confirmación. **Pausar** cierra el proceso de una conversación que te espera; escribir la retoma.

```bash
meltemi conversations
meltemi continue <conversation>
meltemi continue <conversation> "keep going" --mode manual
meltemi continue --last --report
meltemi log <session> --thread
```

`continue` sin instrucción dice qué haría una y no abre nada. El id de cualquier tramo nombra su
conversación. En la interfaz de terminal, el pie sobre una conversación en pausa dice qué hará
Enter; `i` lee el informe, `d` muestra lo que dijo el agente de un fallo y `r` reenvía lo que no
salió.

## Avisos

Los avisos flotan en una esquina de la ventana del escritorio, fuera de la vista. Uno que llega o
se va no mueve nada, y ninguno tapa el compositor ni una pregunta que espera. Cada aviso se va
solo. Dice qué es con un icono y una palabra, y nunca quita el foco de lo que estás escribiendo.

- **Qué avisa.** Una sesión que no estás mirando y espera tu decisión, un turno que terminó, una
  sesión que terminó o se detuvo sola, un permiso que venció, una versión nueva y el resultado de
  algo que acabas de hacer. La sesión que tienes delante no avisa de su propia pregunta ni de su
  propio turno. Por muchos permisos que pida una sesión, tiene un solo aviso, con la cuenta.
- **Cuánto dura.** Diez segundos, o quince, o veinte, o hasta que lo cierres. Una confirmación
  como «Copiado» dura siempre seis. Dejar el puntero o el foco sobre un aviso detiene todos los
  plazos, y al salir vuelven a empezar.
- **A dónde lleva.** Un aviso que nombra una sesión la abre, en su pregunta si hay una esperando.
  Ningún aviso permite ni rechaza un permiso. Eso se decide donde ves lo que apruebas.
- **Lo que se fue queda guardado.** La barra de estado tiene una bandeja, **Avisos**, con los
  últimos cincuenta de esta ejecución. Un fallo, un permiso que se perdió y algo que sigue
  esperando quedan contados ahí como no vistos hasta que abres la bandeja o la sesión que nombran.
  Ábrela con `b` o desde la paleta. Al cerrar la aplicación se vacía.
- **Con Meltemi detrás de otra ventana.** Aparece una ventana pequeña de Meltemi en la misma
  esquina de la pantalla, y dura lo mismo. No quita el foco a la aplicación que estás usando.
  Seguirla trae Meltemi al frente en la sesión que espera. Nombra al agente y el proyecto, nunca
  el título de la sesión, la instrucción ni la respuesta. Se cierra cuando vuelves.

Elige la esquina, la duración, qué avisa y cómo avisa Meltemi fuera de su ventana en
**Ajustes › Avisos**. **Probar aviso** muestra uno con lo que elegiste. Puedes usar la
notificación del sistema en lugar de la ventana de Meltemi. En ese caso la esquina y la duración
las decide tu sistema, y pulsar la notificación no abre la sesión. En Linux con Wayland una
aplicación no puede colocar su propia ventana, así que ahí Meltemi usa la notificación del
sistema.

En la interfaz de terminal un aviso ocupa la línea de alerta diez segundos y después espera en
una lista. La abres con `b` o con `notices` en la paleta, y el pie cuenta los que no has visto.
Para cambiar esa duración, ponla en segundos en tu `config.toml` de usuario. Con `0` el aviso
sigue en la línea hasta que abres la lista:

```toml
[notices]
life-seconds = 20
```

El compañero Android muestra los mismos avisos arriba de la pantalla. Eliges cuánto duran en sus
ajustes.

## Continuar con un cambio

El compositor de escritorio también ofrece **Proponer** y **Explorar**:

| Flujo | Comando CLI | Resultado |
|---|---|---|
| Libre | `meltemi session` | Trabajo en la raíz con los controles de sesión anteriores |
| Proponer | `meltemi propose` | Crear un cambio y pedir al agente que redacte su propuesta |
| Explorar | `meltemi explore` | Explorar el tema sin que el método escriba en el árbol |

Elegir el flujo no aprueba una propuesta ni modifica la constitución del proyecto. Consulta
[el método SDD](metodo-sdd.md) para tareas revisadas y [la referencia CLI](referencia-cli.md)
para los argumentos y códigos de salida.
