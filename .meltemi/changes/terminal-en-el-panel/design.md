# Design — terminal-en-el-panel

Maqueta: `docs/ux/mockups/meltemi-completo.html`, pantalla «Panel lateral», pestaña
«Terminal».

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | En septiembre propusiste escribir en el rumbo que Meltemi no lleva terminal integrada (`abrir-con-lo-tuyo`). No lo firmaste. ¿Se retira esa enmienda? | **Sí**. Se sustituye por una frontera más precisa: la terminal es de la persona y el agente no la usa (D1) |
| P2 | ¿Dónde corre el shell: en la aplicación de escritorio o en el daemon? | **En la aplicación**. En el daemon sería una consola remota por el puente (D2) |
| P3 | ¿Aceptas dos dependencias nuevas para esto? | **Sí**: `portable-pty` y `xterm.js`. Las dos declaran licencia MIT; se comprueba en la primera tarea (D3) |
| P4 | ¿Lo que se escribe en la terminal queda en el registro de la sesión? | **No**. Es trabajo de la persona, y su salida puede llevar secretos (D1) |

## D1 — La terminal es de la persona

Tres reglas, que son la frontera del cambio:

1. **El agente no escribe en ella ni la lee.** No hay verbo del contrato, ni
   herramienta, ni evento que la alcance. El shell corre en el proceso del
   escritorio; el agente habla con el daemon. No se añade ningún puente entre ambos.
2. **Lo tecleado no pasa por el proxy de permisos.** El proxy gobierna lo que pide
   un agente. La persona no se pide permiso a sí misma.
3. **No queda en el registro de la sesión.** El registro dice lo que hizo la sesión
   gobernada. Mezclar ahí lo que tecleó la persona lo haría menos fiable, y la
   salida de una terminal lleva con frecuencia tokens y contraseñas.

La pestaña lo dice la primera vez que se abre, en una línea que se descarta: «Esta
terminal es tuya. Lo que escribas no pasa por los permisos de Meltemi ni queda en el
registro de la sesión».

El único camino de la terminal a la conversación es un gesto: seleccionar texto y
pulsar «Enviar al compositor». El texto entra como una cita en el compositor, sin
enviarse, y la persona decide.

**Lo que se retira de `abrir-con-lo-tuyo`.** Su enmienda decía «ni una terminal
integrada». Se sustituye, sin tocar el rumbo, por esta frontera en la spec
`gui-shell`. El rumbo sigue diciendo que Meltemi no es un editor de propósito
general, y esto no lo contradice.

## D2 — Corre en el escritorio

El lado Rust de la aplicación (`desktop/src/`) lanza el shell en un pseudoterminal y
lo conecta a la webview por los canales de Tauri. El daemon no participa.

Consecuencias, todas buscadas:

- La constitución §4 no obliga a nada: el daemon no gana una capacidad.
- La §3 no se toca: no hay superficie nueva en el daemon ni en el puente remoto.
- La terminal muere con la ventana. Cerrar la aplicación con una terminal abierta
  pide confirmación.
- El teléfono no la tiene.

**Alternativa descartada**: el pseudoterminal en el daemon. Sobreviviría al cierre y
se vería desde el teléfono, pero daría a cada dispositivo enlazado una consola en el
equipo, sin proxy. Es justo lo contrario de lo que el producto promete.

## D3 — Dos dependencias, justificadas (§10)

| Dependencia | Para qué | Licencia | Por qué esta |
|---|---|---|---|
| `portable-pty` (Rust) | Abrir un pseudoterminal en las tres plataformas, con ConPTY en Windows | MIT | Es la pieza de pseudoterminal de WezTerm, mantenida y con Windows como plataforma real. Escribir ConPTY y `forkpty` a mano es código inseguro que habría que mantener |
| `@xterm/xterm` y `@xterm/addon-fit` (webview) | Interpretar las secuencias de la terminal y pintarlas | MIT | Es el emulador que usan VS Code y la mayoría de las aplicaciones de escritorio. Un emulador propio no pasaría `vim` ni `htop` |

Las versiones se fijan al implementar y pasan por `cargo-deny` y por la auditoría de
licencias del paquete de la interfaz. ConPTY existe desde Windows 10 1809, que es el
mínimo que Meltemi ya declara.

El emulador se empaqueta con la aplicación. La webview sigue sin cargar nada remoto.

## D4 — Qué shell y dónde

| Plataforma | Por defecto |
|---|---|
| Windows | `pwsh` si está instalado; si no, `powershell.exe` |
| macOS y Linux | el de la variable `SHELL`; si falta, `/bin/sh` |

- La carpeta inicial es el árbol de la sesión: su worktree o la raíz del proyecto.
- El entorno es el de la persona, sin las variables internas de Meltemi, con
  `TERM=xterm-256color` y `TERM_PROGRAM=meltemi`.
- El shell se cambia en Ajustes, de ámbito usuario. **Nunca se lee de `.meltemi/` de
  un proyecto**: un repositorio clonado no puede decidir qué programa se lanza.

## D5 — Comportamiento

- **Varias.** Cada terminal es una pestaña del panel, hasta cuatro por ventana.
- **Abierta por un gesto, con su comando.** Otra pantalla del escritorio puede abrir
  una terminal con un comando ya escrito cuando la persona lo pide: es el caso de
  «Iniciar sesión» de `entrar-desde-la-flota`, que hoy prevé la terminal de fuera.
  Quien lo lanza sigue siendo la persona, con su clic. Un agente o el daemon, nunca.
- **Historial.** 5.000 líneas en memoria por terminal. Nada en disco.
- **Cerrar.** La X de la pestaña termina el shell y lo que cuelgue de él. Si hay un
  proceso corriendo, pide confirmación.
- **Teclado.** Ctrl+` abre la terminal y alterna el foco con el compositor. Dentro
  de la terminal, todas las teclas son suyas salvo ese acorde y Ctrl+Alt+B: Esc no
  cierra nada y los dígitos no cambian de vista.
- **Copiar y pegar.** Ctrl+Mayús+C y Ctrl+Mayús+V en Windows y Linux, Cmd+C y Cmd+V
  en macOS. Pegar varias líneas pide confirmación, mostrándolas.
- **Portapapeles.** Un programa no puede escribir en el portapapeles por secuencias
  de escape.
- **Enlaces.** Ctrl+clic abre una URL en el navegador de la persona.
- **Tema.** Los colores salen de los tokens del design system, en claro y en oscuro.
  La fuente es la monoespaciada de la interfaz.
- **Tamaño.** La terminal se ajusta al panel cuando este cambia de ancho.

## D6 — Accesibilidad

- El modo de lector de pantalla del emulador se activa con la preferencia del
  sistema.
- El foco entra y sale con teclado, sin trampa: Ctrl+` siempre vuelve al compositor.
- El cursor no parpadea con `prefers-reduced-motion`.

## Pantallas

**Pestaña Terminal**: rótulo «Terminal» o «Terminal 2» · carpeta en la cabecera del
panel («meltemi-ide · main») · la terminal · con texto seleccionado, «Enviar al
compositor» y «Copiar».

**Primera vez**: «Esta terminal es tuya. Lo que escribas no pasa por los permisos de
Meltemi ni queda en el registro de la sesión.» · «Entendido».

**Pegar varias líneas**: «Vas a pegar 6 líneas en la terminal» · las líneas ·
«Pegar» · «Cancelar».

**Cerrar con algo corriendo**: «Hay un proceso en marcha en esta terminal. Cerrarla
lo termina.» · «Cerrar» · «Cancelar».

**Ajustes › Herramientas**: «Shell de la terminal» con su valor y «Restablecer».

## Lo que no se verificó

- Que `portable-pty` y las versiones actuales de `xterm.js` pasen las auditorías de
  licencias y de avisos del repositorio. Es la primera tarea.
- Si se puede saber, en las tres plataformas, que un shell tiene un proceso
  corriendo para pedir confirmación al cerrar. Si no se puede, se confirma siempre.
- El rendimiento del emulador en WKWebView y en WebKitGTK con mucha salida.
- Que ConPTY termine todo el árbol de procesos al cerrar. El crate
  `core/meltemi-process` ya lo resuelve para los agentes y se reutiliza.

## Lo que la implementación precisó

Donde el diseño no decía cómo, o la medida dijo otra cosa, se hizo lo más
cercano a su intención. La medida completa está en
`docs/research/terminal-en-el-panel-medida.md`.

**Las dependencias (D3)**

- Versiones fijadas: `portable-pty =0.9.0`, `@xterm/xterm 6.0.0` y
  `@xterm/addon-fit 0.11.0`, las últimas estables el 2026-12-24. Las tres son MIT
  y los dos paquetes de npm no tienen dependencias. `cargo deny` y `npm audit`
  pasan sin ninguna excepción nueva.
- `@xterm/xterm` 6 es una versión mayor; D3 no fijaba ninguna.
- `portable-pty` se declara en `desktop/Cargo.toml` y no en el espacio de
  trabajo: solo el escritorio lanza el shell, y así ningún otro crate lo toma
  con un `workspace = true`.
- D3 lo llamaba «mantenido». Su última versión es de febrero de 2025: estable y
  poco publicado. La mitigación de la tabla de riesgos se mantiene.
- El prototipo se midió en Windows. Lo de macOS y Linux está leído en el código
  del crate, no medido.

**Lo que la medida añadió**

- ConPTY pregunta por el cursor al arrancar y no deja salir nada hasta que la
  terminal responde. El emulador responde solo; el escritorio pasa esa respuesta
  al shell como cualquier otra tecla.
- Cerrar la pseudoconsola no basta para terminar el shell si nadie respondió.
  El cierre termina primero el árbol con `meltemi-process` y después suelta la
  pseudoconsola.
- `portable-pty` carga una `conpty.dll` por nombre, lo que incluye la carpeta
  actual del proceso, que puede ser la de un proyecto clonado. Antes del primer
  pseudoterminal, el escritorio quita la carpeta actual del orden de búsqueda de
  bibliotecas. Medido: el ajuste no pasa a los hijos, así que los programas de
  la persona no notan nada.

**El módulo del escritorio (D2, D4, D5)**

- `desktop/src/terminal.rs`. Sus comandos son los de un plugin, `terminal`
  (`open`, `write`, `resize`, `close`), y no cuatro comandos más de la
  aplicación: Tauri comprueba siempre contra las capacidades los comandos de un
  plugin, y así ninguna ventana los alcanza sin que una capacidad los nombre.
- La salida no viaja como evento de la aplicación, que cualquier ventana puede
  escuchar, sino por el canal (`Channel`) que la webview entrega al abrir: un
  `ArrayBuffer` por trozo y, al final, `{ "exit": código }`.
- El tope de cuatro lo aplica el escritorio, por ventana, y la negativa lleva el
  tope. Una ventana no alcanza las terminales de otra. Al destruirse una ventana
  se cierran las suyas, y al salir la aplicación, todas.
- La carpeta tiene que existir y venir con ruta absoluta; si no, se rehúsa.
  `portable-pty` caería en silencio a la carpeta personal.
- El shell se toma siempre por ruta absoluta: las entradas relativas del `PATH`
  no cuentan, Windows PowerShell se nombra por su ruta en System32 y un `SHELL`
  que no empieza por `/` cae a `/bin/sh`. Un nombre se busca, y la búsqueda
  puede encontrar un ejecutable que un repositorio puso en el camino.
- Argumentos: `-NoLogo` en Windows, como lo abre Windows Terminal; `-l` en
  macOS, el shell de inicio de sesión que abren Terminal e iTerm, que es donde
  está el `PATH` de la persona. En Linux, ninguno. Lo de macOS está leído, no
  medido.
- Las variables internas son todas las que empiezan por `MELTEMI_`, en
  cualquier caja: el daemon reserva el mismo prefijo. Se quitan del entorno que
  `portable-pty` arma, que en Windows suma al del proceso las variables del
  registro de la persona; una terminal abierta después de instalar algo ve su
  `PATH` nuevo.
- Cerrar termina primero el árbol (el *job object* en Windows), suelta después
  el pseudoterminal y por último se asegura del shell (`SIGHUP` y luego
  `SIGKILL` fuera de Windows). En macOS y Linux el ámbito es inerte y el árbol
  cae porque el shell, líder de su sesión, se lleva su trabajo en primer plano.
  Un trabajo en segundo plano de un shell que no reenvía `SIGHUP`, como `dash`,
  sobrevive, como en cualquier terminal. Leído, no medido.
- Un `write` lleva como mucho 1 MiB; un tamaño, como mucho 1.000 columnas o
  filas. Un tamaño de cero se rehúsa.

**Los permisos (tarea 2.2)**

- Una capacidad propia, `desktop/capabilities/terminal.json`, y no una línea más
  en `default.json`: concede a la ventana principal los cuatro permisos
  (`terminal:allow-open`, `-write`, `-resize`, `-close`) y nada más. La ventana
  emergente de avisos no los tiene.
- Los permisos existen porque `desktop/build.rs` declara el plugin con sus
  cuatro comandos. Una prueba comprueba que la capacidad, el script de
  compilación y el registro del plugin nombran los mismos.
- Los comandos de la aplicación siguen como estaban: Tauri solo los comprueba
  contra las capacidades si la aplicación declara un manifiesto propio, y
  entonces tendría que conceder uno a uno todos los que ya existen. Eso no es de
  este cambio.

**La pestaña (tarea 2.3)**

- **Pestañas numeradas.** Una conversación puede tener hasta cuatro terminales:
  «Terminal», «Terminal 2», «Terminal 3» y «Terminal 4». Una nueva toma el número
  libre más bajo.
- **El acorde y el menú hacen cosas distintas.** Ctrl+` va a la terminal que está
  al frente o, si no, a la última abierta, y abre una si no hay ninguna. La
  entrada «Terminal» del menú «+» abre siempre una nueva. El tope de la ventana
  se dice en un aviso antes de pedírselo al escritorio, y si el escritorio rehúsa
  de todos modos, la pestaña lo dice.
- **La terminal vive más que su vista.** Ocultar el panel, poner otra pestaña al
  frente o cerrar la pestaña de la conversación deja el shell corriendo; al
  volver se ve la misma terminal. La terminan la X de su pestaña, el cierre de la
  ventana y la recarga de la página: el escritorio cierra las terminales de una
  página que vuelve a cargar, porque ya no queda quién las muestre.
- **Una pestaña de terminal no se guarda en disco.** El escritorio la quita del
  estado de la interfaz al escribirlo, así que tras reiniciar no vuelve una
  pestaña de un shell que ya no existe.
- **La carpeta** es la que la sesión declara (`projectRoot`). La cabecera nombra
  esa carpeta y **no la rama**: la maqueta dice «meltemi-ide · main», pero el
  escritorio no tiene cómo leer la rama sin un `git` que no corre.
- **Los colores.** El fondo, el texto y el cursor son los tokens de la interfaz;
  los dieciséis colores que un programa puede pedir son tokens nuevos
  (`--term-*`), en claro y en oscuro, con los seis que ya tienen significado en
  la interfaz (rojo, verde, amarillo, azul, cian) tomados de ella. El emulador
  mantiene un contraste mínimo de 4,5 con el fondo.
- **La fuente** es `--font-mono` al tamaño de `--fs-dense`, que sigue la escala de
  texto de Ajustes.
- **En Windows** se le dice al emulador que el pseudoterminal es ConPTY, sin el
  número de compilación: el emulador no reajusta las líneas al cambiar el ancho,
  que es lo seguro en las versiones de Windows 10 que Meltemi admite.
- **Escenario de navegador** (`npm run test:terminal-ui`) sobre un escritorio
  simulado: un navegador no corre un shell, así que el plugin responde como el
  escritorio y lo que se pinta, se teclea y se pega es real. El escenario del
  panel recorre ahora la cuarta entrada del menú, porque la tercera es Terminal.

**El teclado (tarea 2.4)**

- **Dentro de la terminal ceden todos los atajos del armazón**: los acordes de las
  otras pestañas (Ctrl+Mayús+D, F y L), Ctrl+K, Ctrl+P, Ctrl+N, F10, Esc y los
  dígitos. En un shell significan otra cosa: Ctrl+K borra la línea y Ctrl+P trae
  la orden anterior. Quedan Ctrl+`, que vuelve al compositor, y Ctrl+Alt+B, que
  oculta el panel.
- **Copiar es Ctrl+Mayús+C** (Cmd+C en macOS) y copia la selección; sin
  selección no hace nada. Ctrl+C sigue siendo la interrupción del shell.
- **Pegar es Ctrl+Mayús+V** (Cmd+V en macOS), y lo hace el pegado del sistema:
  la tecla no escribe nada por sí misma, y lo que el sistema pega pasa primero
  por la terminal. Ctrl+V llega al shell, que en PowerShell pega por su cuenta.
  Que WebKitGTK convierta Ctrl+Mayús+V en un pegado no se comprobó.

**Lo que se pega y los enlaces (tarea 2.5)**

- **Se confirma todo pegado que lleve un salto de línea**, aunque sea una sola
  línea: el shell la ejecuta en cuanto llega, sin que nadie pulse Intro. La
  confirmación cuenta las líneas, las muestra y empieza en «Cancelar». Lo que no
  lleva salto se escribe sin preguntar.
- **El portapapeles queda cerrado** porque no se instala el complemento que lo
  abre, y además la terminal responde en código a la secuencia OSC 52 sin hacer
  nada, para que una versión futura del emulador no lo abra sin que se note.
- **Enlaces sin dependencia nueva.** Las direcciones web se reconocen con un
  proveedor de enlaces propio, no con `@xterm/addon-web-links`, que D3 no
  aprobó. Se abren con Ctrl+clic (Cmd+clic en macOS) por un comando nuevo del
  escritorio, `open_link`, que solo acepta `http` y `https` enteras y las da
  al abridor del sistema. Los hiperenlaces que escribe un programa (OSC 8) pasan
  por la misma regla. El gesto sobre un enlace no se ejerció en el navegador:
  lo cubren las pruebas de la regla y del comando.
- **Capturas** en `artifacts/terminal-en-el-panel/` del espacio de trabajo, con
  `node scripts/terminal-shots.mjs`: la pestaña en oscuro y en claro y la
  confirmación de un pegado.

**Cerrar (tarea 2.6)**

- **Saber si hay algo corriendo.** En Windows, el *job object* del shell cuenta
  todo lo que lanzó, a cualquier profundidad; más procesos que el shell es algo
  corriendo. Para eso `meltemi-process` gana una consulta,
  `Scope::processes`, que solo cuenta: el daemon no la usa ni gana nada con
  ella. En macOS y Linux se mira el grupo en primer plano de la terminal: un
  programa en primer plano se lo quita al shell; uno en segundo plano no, y no se
  ve. Leído, no medido. Donde no se puede saber, se pregunta siempre.
- **La X de una terminal con algo corriendo pregunta**: «Hay un proceso en
  marcha en esta terminal. Cerrarla lo termina.» · «Cerrar» · «Cancelar». Sin
  nada corriendo, cierra sin preguntar.
- **Cerrar la ventana con terminales abiertas pregunta siempre**, corra algo o
  no, y dice cuántas hay. Va antes de la guarda de archivos sin guardar.
- Un comando más del escritorio, `running`, con su permiso en la capacidad de
  la terminal.

**La primera vez y «Enviar al compositor» (tarea 3.1)**

- **La línea de la primera vez** sale una sola vez en la aplicación, en la
  primera terminal que se abre, y se guarda en el estado de la interfaz
  (`terminalNoticeSeen`) al pulsar «Entendido».
- **«Enviar al compositor» y «Copiar»** aparecen en la cabecera de la pestaña
  mientras hay texto seleccionado. Enviar añade la selección al final de lo que
  se está escribiendo como una cita de Markdown (`> ` en cada línea), deja el
  foco en el compositor y no envía nada.

**El shell en Ajustes (tarea 3.2)**

- **«Shell de la terminal»** está en Ajustes › Herramientas, en una sección
  «Terminal», con «Guardar» y «Restablecer». Muestra el shell por defecto de la
  plataforma, que pregunta al escritorio con un comando nuevo, `info`.
- **El valor es un programa con su ruta completa, sin argumentos.** Se lanza tal
  cual, sin buscarlo: un nombre se buscaría desde una carpeta que un repositorio
  controla. Un valor que no nombra un programa se rehúsa al abrir, con un aviso
  que dice cambiarlo, y no se cae en silencio a otro shell.
- **La interfaz nunca nombra el programa.** El escritorio lee la elección del
  estado de la persona, en su carpeta de datos, cada vez que abre una terminal.
  Una prueba comprueba que el módulo no lee nada de un proyecto.

**Accesibilidad (tarea 3.3)**

- **El modo de lector de pantalla del emulador** se activa en Windows cuando el
  sistema dice que hay un lector en marcha (`SPI_GETSCREENREADER`, que todo
  lector de Windows levanta), y lo pregunta el escritorio por `info`. En macOS y
  Linux el escritorio no tiene a quién preguntar, así que Ajustes › Herramientas
  lleva «Leer la terminal con un lector de pantalla», que también vale en
  Windows. D6 solo nombraba la preferencia del sistema; la casilla es lo que
  falta donde no se puede leer.
- **El cursor no parpadea con `prefers-reduced-motion`**, y cambia en cuanto
  cambia la preferencia, en todas las terminales abiertas.
- **La salida con teclado** es el acorde de la terminal, que siempre vuelve al
  compositor (tarea 2.4). Tab es del shell, que lo usa para completar.
- **El recorrido con un lector real** en Windows y macOS no se hizo: la tarea
  3.3 queda abierta por eso.

**Catálogo y guías (tarea 3.4)**

- Cada texto de la terminal se escribió en el catálogo en español e inglés con la
  tarea que lo trajo; la prueba de paridad del catálogo y el lint de
  internacionalización lo sostienen.
- La guía del escritorio es `docs/sesion-libre.md` y su gemela
  `docs/es/sesion-libre.md`: ganan la fila **Terminal** en la tabla del panel y
  la sección «Your terminal» / «Tu terminal». `docs/faq.md` y `docs/es/faq.md`
  ganan «Is the terminal governed?» / «¿La terminal está gobernada?».

**El sistema de diseño (tarea 3.5)**

- `docs/ux/design-system.md` gana los diecisiete tokens de la terminal con sus
  valores en claro y en oscuro, la pestaña Terminal en la arquitectura del
  panel, las teclas y el anillo de foco en «Focus and keyboard», y el parpadeo
  del cursor en «Motion»: es el único parpadeo de la interfaz, porque un cursor
  quieto en una terminal se lee como un programa detenido, y se apaga con
  `prefers-reduced-motion`.

**La frontera, probada (tarea 2.7)**

- `core/meltemid/tests/terminal_boundary.rs` recorre los esquemas de
  `proto/schemas/v1` (métodos, eventos y valores fijos, campos), las constantes
  de `meltemi-proto` y los métodos que el daemon atiende o emite, y falla si
  alguno nombra la terminal. Además pregunta a un daemon de prueba, en un
  extremo privado, siete verbos de terminal, y espera «método no encontrado» en
  todos.
- La misma prueba comprueba que el módulo del escritorio no tiene camino al
  daemon y que ningún crate del que se construye el daemon enlaza
  `portable-pty`.
- La palabra queda para la terminal del panel: un método, evento o campo que
  hable de otra cosa, como el estado final de un turno, usa otra.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Se entiende que la terminal está gobernada | La línea de la primera vez y la documentación; no hay registro ni permisos que la nombren |
| Alguien propone después que el agente la use | La frontera está en la spec, en lenguaje normativo, con su escenario |
| Un proyecto clonado cambia el shell | El ajuste es solo de usuario |
| Pegar algo dañino sin verlo | Confirmación al pegar varias líneas |
| La dependencia deja de mantenerse | Está aislada en un módulo del escritorio; el daemon no depende de ella |
| Queda un proceso huérfano | Cierre del árbol de procesos con `meltemi-process`, con prueba en Windows |

## Entregas

1. Medición y dependencias. 2. La terminal en el panel. 3. Enviar al compositor,
ajuste del shell y documentación.
