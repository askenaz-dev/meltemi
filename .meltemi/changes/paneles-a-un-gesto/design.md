# Design — paneles-a-un-gesto

Maqueta: `docs/ux/mockups/meltemi-completo.html`, pantallas «Sesión» y «Panel
lateral».

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Este panel sustituye a `panel-dividido`, que se retira? | **Sí**. Cubre lo que aquella buscaba (conversación y diff a la vez) sin convertir la ventana en un gestor de paneles |
| P2 | Tu captura trae «Browser». ¿Meltemi lleva un navegador dentro? | **No**. La webview no carga contenido remoto; un enlace se abre en tu navegador |
| P3 | ¿El panel nace cerrado? | **Sí**. A 900 px de ancho le quita sitio a la conversación; se abre con un gesto y cada conversación recuerda el suyo (D1) |
| P4 | ¿Qué muestra «Cambios»? | **Lo que cambió en la carpeta desde que empezó la sesión**, no todo lo que está sin confirmar (D3) |
| P5 | ¿«Tareas» sustituye a la franja del coordinador? | **Sí**. Devuelve esa altura a la conversación (D6) |

## D1 — Un panel de la sesión, que nace cerrado

La pantalla de sesión pasa de una columna a dos cuando la persona lo pide: la
conversación a la izquierda, con su compositor, y el **panel lateral** a la derecha.
El panel no es del armazón: cada conversación tiene el suyo, con sus pestañas.

- **Medidas.** La conversación conserva 420 px como mínimo. El panel mide entre 320
  px y el 60 % del área, con 420 px por defecto. Su borde se arrastra y se mueve con
  el teclado, como el de la barra lateral (`Sidebar.svelte:376-392`). El ancho se
  recuerda para toda la aplicación.
- **Cuando no cabe.** Si el área no da para 420 + 320 px, el panel se abre **encima**
  de la conversación, con «Volver a la conversación» y Esc. Con la ventana en su
  mínimo de 900 px y la barra lateral desplegada, ese es el caso. No se pliega la
  barra lateral por su cuenta: nada cambia sin un gesto.
- **Lo que se recuerda.** Qué pestañas tenía abiertas cada conversación y cuál
  estaba al frente, en el estado de la interfaz, para las 50 conversaciones más
  recientes.
- **El compositor no se parte.** Sigue debajo de la conversación, con su ancho. La
  pregunta de un permiso sigue ahí.

`escritorio-compacto` rechazó «un inspector lateral permanente» porque a 900 × 600
quita ancho a la conversación (`escritorio-compacto/design.md:19`). Este no es
permanente: nace cerrado.

**Alternativa descartada**: `panel-dividido`, dos paneles que alojan pestañas
enteras. Obliga a decidir qué panel recibe las teclas, a mover pestañas entre
paneles y a dos compositores a la vista. Lo pedido es más pequeño.

## D2 — El menú «+»

Un botón «+» con el nombre accesible «Abrir en el panel». Está en dos sitios: al
final de la cabecera de la sesión, cuando el panel está cerrado, y al final de la
tira de pestañas del panel, cuando está abierto. Abre un menú (`role="menu"`, el
mismo patrón que `Chip.svelte`), que se recorre con flechas y se cierra con Esc.

| Entrada | Acorde | Qué abre |
|---|---|---|
| Cambios | Ctrl+Mayús+D | Lo que la sesión cambió |
| Archivos | Ctrl+Mayús+F | El árbol del proyecto y un lector |
| Terminal | Ctrl+` | `terminal-en-el-panel` |
| Registro | Ctrl+Mayús+L | El registro de la sesión |
| — | | |
| Chat lateral | Ctrl+; | `chat-lateral` |
| Tareas | | Trabajadores y cola |
| Sesión | | Con qué corre: `sesion-a-medida` |

- Los cuatro acordes de la captura se conservan tal cual. En macOS, Cmd en lugar de
  Ctrl. Ninguno choca con los que hay (`App.svelte:577-650`).
- Un acorde abre su pestaña y le da el foco. Pulsado con el foco ya en ella, lo
  devuelve al compositor. No cierra: cerrar es la X de la pestaña o Supr sobre ella.
- «Mostrar u ocultar el panel»: Ctrl+Alt+B.
- Una entrada cuya capacidad no existe en esa instalación no se dibuja.
- Otro cambio puede abrir en el panel una pestaña propia que no está en el menú,
  porque solo tiene sentido en un momento: es el caso de «Informe», de
  `conversacion-que-continua`.
- Las mismas acciones están en el menú «Ver» y en la paleta.
- Los dígitos que cambian de vista no actúan con el foco dentro del panel, igual que
  no actúan dentro de un campo.

## D3 — Cambios

**Una capacidad nueva del daemon.** `session/changes` devuelve los archivos que
cambiaron en el árbol de la sesión desde su punto de restauración: ruta, clase
(añadido, modificado, borrado, renombrado), líneas añadidas y quitadas, y si es
binario. `session/diff` devuelve el diff de un archivo, con un tope y la marca de
que se truncó. El daemon ya toma ese punto antes del primer turno de una sesión
libre, como una referencia técnica bajo `refs/meltemi/checkpoints/`
(`free_session.rs:258-317`); aquí se compara contra él.

- **Qué incluye.** Todo lo que cambió en la carpeta desde ese punto, lo haya hecho
  el agente o la persona. No se pueden separar, y la pestaña lo dice.
- **Sin punto de restauración.** En una carpeta que no es un repositorio, la pestaña
  lista los archivos que el agente tocó según el registro, sin diff, y dice por qué.
- **Cuándo se actualiza.** Al terminar una herramienta que edita, borra o mueve, y
  con su botón. No hay vigilancia del disco.
- **Qué se puede hacer.** Ver el diff, abrir el archivo en el editor de la persona,
  mencionarlo en el compositor y copiar su ruta. No se prepara ni se confirma.
- **Varios tramos.** Cuando la conversación tiene tramos anteriores con su punto, un
  selector ofrece compararla desde cualquiera de ellos.

**Paridad.** TUI: una vista de cambios dentro de la sesión, con el lector de diff del
tablero de carrera. CLI: `meltemi changes <sesión> [--diff [ruta]] [--json]`.
Android: una hoja «Cambios» con el lector que ya existe (`MobileReviewDiff.svelte`).

**Alternativa descartada**: mostrar el estado de git (todo lo que está sin
confirmar). Mezcla el trabajo que la persona tenía a medias antes de empezar con lo
que hizo la sesión.

## D4 — Archivos

El árbol es el que ya pinta el Editor (`repo/map`) y el lector usa la lectura que
ya existe en el escritorio (`tree_read`, acotada a la raíz del proyecto), en modo de
solo lectura. Buscar usa `tree_search`. Una ruta de la conversación se abre aquí.
«Abrir en el Editor» y «Abrir con…» llevan a editar.

Es solo cliente: no nace deber de paridad. El teléfono no la tiene.

## D5 — Registro

La pestaña muestra el mismo registro que hoy sustituye a la conversación. El
conmutador «Conversación / Registro» sale de la cabecera. En una ventana estrecha,
donde el panel tapa la conversación, el resultado es el de hoy.

## D6 — Tareas

Lista lo que la sesión tiene corriendo además de su turno:

- Los **trabajadores** que lanzó un coordinador (`lead/list`, `lead/status`), con
  estado, agente, rama, «Abrir» y «Detener». Es el contenido de `LeadPanel.svelte`,
  que deja de ser una franja sobre la conversación.
- Los **participantes** de un trabajo con varios agentes.
- La **cola** de mensajes que esperan turno, con «Quitar».

La cabecera de la sesión muestra la cuenta («3 tareas») como acceso a la pestaña.
Vacía, dice «Esta sesión no tiene nada corriendo aparte de su turno».

## D7 — La cabecera en una fila

Queda: avatar, título, estado, agente y configuración, fecha, y a la derecha buscar
en la conversación, la cuenta de tareas y «+». Añadir participante, variante, el
perfil de Forge y los detalles pasan a la pestaña «Sesión». Copiar todo y las marcas
de tiempo pasan al menú de la conversación. Es lo que ya pide «La pantalla de
sesión conserva sus medidas».

## D8 — El teléfono

`Mobile.svelte` no tiene sitio para dos columnas. La sesión abierta gana un «+» en
su cabecera con «Cambios», «Registro» y «Tareas», cada una como hoja a pantalla
completa con «Volver». «Archivos» y «Terminal» no están en el teléfono.

## Pantallas

**Menú «+»**: las entradas y acordes de la tabla de D2.

**Cambios**: «7 archivos · +182 −40 · desde las 10:42» · «Actualizar» · filas «M
src/cart/total.ts +12 −3» · al abrir una, su diff con «Abrir en el editor» y
«Mencionar». Nota fija: «Incluye lo que tú cambiaste en la carpeta desde entonces».
Vacía: «Esta sesión no ha cambiado ningún archivo». Sin punto: «Esta carpeta no
tiene punto de restauración. Se listan los archivos que el agente tocó, según el
registro».

**Archivos**: campo «Buscar en el proyecto» · árbol · lector con la ruta y «Abrir en
el Editor».

**Tareas**: «2 trabajadores · 1 mensaje en cola» y sus filas.

**Panel encima**: «Volver a la conversación».

## Lo que no se verificó

- macOS y Linux: la medida y las pruebas de la tarea 2 corrieron en Windows; CI las
  corre en las tres.
- Un repositorio con índice partido, índice disperso, monitor del sistema de archivos
  o filtros como LFS. El daemon desactiva los tres primeros para sus llamadas; un
  filtro `clean` corre al leer un archivo cambiado, como con `git status`.
- Que copiar el índice de la persona no estorbe a un `git` suyo que lo reemplace en ese
  instante. Se lee de una vez y sin retenerlo; no se provocó la carrera.
- **Las superficies se probaron sobre un daemon simulado.** Los escenarios de navegador
  (`npm run test:panels-ui`, `npm run test:mobile-ui`) montan el armazón real sobre
  respuestas de prueba; no corren en CI. Ninguna pestaña se abrió contra el daemon
  real ni con un agente real: es la tarea 5.4.
- **El recorrido con lector de pantalla** (tarea 5.2). Los nombres accesibles, los
  roles y el foco se comprueban en las pruebas; no se escuchó con un lector.
- **La aplicación Android empaquetada.** Las hojas se probaron en el navegador a
  390 px, no en un teléfono ni en el emulador.
- **macOS**: los acordes aceptan `Cmd` en lugar de `Ctrl`; no se pulsaron en un Mac.

## Lo que la implementación precisó

**La medida (tarea 2.1)**, en `docs/qa/2026-12-24-cambios-de-una-sesion-medida.md`.
No contradice D3: lo precisa.

- **El punto incluye lo que no tenía seguimiento.** Un archivo nuevo aparece como
  añadido, y uno que estaba sin seguimiento y cambió, como modificado.
- **Comparar cuesta lo que `git status`**: 294 ms en un repositorio de 800 archivos y
  508 ms en uno de 50 000. Por eso los topes son de lo que se envía y no de tiempo:
  2 000 archivos por respuesta y 256 KiB por diff.
- **No se compara con `git diff <punto>`**, que no ve lo nuevo y da por borrado lo que
  el punto contiene y el índice de la persona no. Se compara por un índice privado, en
  los datos del daemon, que parte de una copia del de la persona.
- **La copia conserva la hora del índice de la persona.** Git sabe qué archivo tiene
  que volver a leer comparando su fecha con la del índice: uno escrito en el mismo
  segundo que el índice se lee otra vez. Una copia fechada ahora escondía esos archivos
  donde el reloj cuenta segundos, como hace git en macOS. Se vio el 2026-12-24 en la
  CI de macOS de una pull request: una lista que tenía un archivo modificado lo perdió
  en la llamada siguiente, un segundo después. No se pudo reproducir en Windows ni con
  una prueba que no dependa del reloj, porque en Unix escribir un archivo cambia una
  fecha que no se puede volver a poner; lo cubre una prueba del mecanismo.
- **Lo que el daemon escribe en el proyecto queda fuera** (`.meltemi/checkpoints/`,
  `.meltemi/worktrees/`, `.meltemi/edits/`). El punto contiene el índice auxiliar con
  que se tomó y su cerrojo: sin esa exclusión, toda sesión mostraría archivos que nadie
  tocó. Mover ese índice fuera del proyecto queda como propuesta para
  `checkpoints-rollback`.

**El contrato (tarea 2.2).** `session/changes` y `session/diff`, en
`proto/schemas/v1/session-changes.schema.json`. Donde se aparta de D3 o lo concreta:

- **Un carril no delega en `worktree/diff`: compara contra la misma base.** El punto
  de una sesión en un carril es la revisión de la que se cortó (`lane_base`), que es
  contra lo que compara el tablero. Pero se lee como cualquier otra sesión, así que
  también lista lo que quedó en el carril sin confirmar y sin seguimiento, que el
  tablero no ve. De una base no se dice cuándo se tomó: es una revisión, no una
  instantánea.
- **Cada tramo se compara desde el punto que tomó.** Al escribirse esta change, una
  continuación no tomaba punto propio y se comparaba desde el del tramo que lo tomó.
  Con `conversacion-que-continua` D8, el tramo nuevo toma el suyo, como al abrir, y
  la respuesta dice de qué tramo es el punto. El selector de la tarea 3.2 tiene una
  entrada por tramo.
- **«Renombrado» solo se dice de un archivo movido con su contenido intacto.** Movido
  y editado, es uno borrado y uno añadido. Reconocer parecidos pediría escribir en el
  repositorio o comparar a mano.
- **El contenido de un archivo que guarda secretos no se envía.** `.env`, una clave,
  un `.pem`: la misma lectura del nombre que hace preguntar a un agente antes de
  abrirlo. Se lista con sus cuentas y marcado; su diff llega vacío y dice por qué. Es
  la opción prudente para un contrato que también lee el teléfono; si el mantenedor
  prefiere verlo en el escritorio, es una decisión suya.
- **Un binario se lista sin cuentas y su diff llega vacío y marcado.**
- **Lo que se envía se puede imprimir.** El diff llega sin caracteres de control, que
  en una terminal mueven el cursor o cambian el título, y con las líneas cortadas a
  2 000 caracteres. Un corte, al final o dentro de una línea, se marca.
- **Sin punto no es un error.** La respuesta dice cuál de cinco razones: no es un
  repositorio, no tiene historia, la sesión no tomó punto, el punto ya no existe o la
  carpeta ya no existe. `session/diff` responde lo mismo, sin diff.
- **Un proyecto que es una carpeta de un repositorio mayor** se lee desde esa
  carpeta: las rutas se nombran desde ella y lo de fuera no se lista.

**La salida sin punto (tarea 2.3).** No hizo falta ningún evento nuevo en el registro.

- **Se lee de las llamadas a herramienta que el registro ya guarda tal cual.** Cuenta
  la que declara editar, borrar o mover y que corrió, con todas las rutas que nombra:
  la misma lectura que hacen las reglas de permisos de una petición. La que solo se
  pidió, o falló, no tocó nada: una escritura denegada se anuncia y luego se da por
  fallida.
- **Un agente que no anuncia sus llamadas no deja nada que listar.** La respuesta dice
  que no hay punto y trae la lista vacía; no se deduce nada de las preguntas de
  permiso, que el registro no enlaza con su respuesta.
- **Solo el registro de esa sesión**, no el de los tramos que continúa.
- Los archivos llevan la clase `touched`, sin cuentas. Uno de fuera de la carpeta va
  con la ruta que el agente escribió.

**El verbo (tarea 2.4).**

- **`changes` ya existía.** Sin argumentos lista las changes del método, y así sigue.
  Con una sesión, `changes <sesión>` lee lo que esa sesión cambió: es lo que pide la
  spec. Un mismo verbo con dos lecturas según lleve o no una sesión; la ayuda lo dice
  en dos entradas. La sesión va primero, para que lo que siga a `--diff` solo pueda
  ser una ruta.
- **La salida estándar lleva solo lo pedido**: una línea por archivo, o el diff.
  Contra qué se compara, lo que no se imprimió y por qué (un diff cortado, un binario,
  un archivo con secretos) y la falta de punto van a la salida de error, para que una
  tubería lea solo archivos o solo un diff.
- **`--diff --json` sin ruta** imprime una lista con la respuesta de `session/diff` de
  cada archivo.
- La prueba de `--json` contra el schema lee el schema del contrato y comprueba las
  palabras clave que usa. El validador completo lo corre la suite de conformidad del
  contrato; traerlo a las pruebas de la CLI habría sido una dependencia nueva para ese
  crate.

**La vista del shell (tarea 2.5).**

- **La tecla es `c`**, en el detalle de una sesión viva o histórica, y el pie del
  detalle la anuncia. Abre un nivel bajo la sesión, como el tablero de carrera; Esc
  vuelve a la sesión, no a la lista.
- **La misma lectura que el tablero**: una fila por archivo con signo, cuentas y
  palabra; `j`/`k` recorren, las flechas panean, y el archivo en foco abre su diff bajo
  su fila, con el tope de 80 líneas del tablero o las que quepan en pantalla, y la
  cuenta de las que quedan. El diff de un archivo se pide la primera vez que el foco
  cae en él.
- **Se actualiza con `r`.** No se actualiza sola al terminar una herramienta, que es
  lo que D3 pide a la pestaña del escritorio: el shell no vigila el flujo de la sesión
  desde esta vista.
- Las palabras de la vista viven en su módulo, en los dos idiomas y con su prueba de
  que no falta ninguna, y no en el catálogo general del shell.

**El panel y su menú (tareas 1.1 a 1.4).**

- **Encima, el panel ocupa el sitio de la conversación y nada más.** La cabecera de la
  sesión y el compositor siguen a la vista: una pregunta de permiso que espera nunca
  queda debajo. La conversación tapada no recibe el foco.
- **Esc cierra el panel cuando tapa la conversación.** Al lado, Esc dentro del panel
  devuelve el foco al compositor y no cierra nada. Si hay un menú o un diálogo
  abierto, Esc es suyo primero.
- **Los avisos no se mueven.** Siguen flotando en su esquina, por encima del panel
  como por encima de la conversación, y siguen sin tapar el compositor ni una
  pregunta. Abrir el panel no los desplaza.
- **Buscar abre el Registro.** La búsqueda de la cabecera resalta líneas del registro,
  así que abre esa pestaña al lado en vez de cambiar la lectura.
- **«Marcas de tiempo» y «Copiar todo» van en la cabecera de la pestaña Registro**, que
  es sobre lo que actúan. D7 las mandaba al «menú de la conversación», que no existe.
- **Una conversación que continúa en otra sesión se lleva su panel.**
- **La tira del panel no se desplaza**: cada pestaña cede su nombre antes que su icono,
  y son pocas. La regla del sistema de diseño no deja ocultar una barra de
  desplazamiento sin dar otro modo de recorrerla.
- **El menú ofrece lo que la instalación tiene.** Terminal y Chat lateral conservan su
  sitio y su acorde en la lista, y no se dibujan ni responden hasta que lleguen sus
  cambios.
- **Sin conversación al frente**, las entradas del menú «Ver» se muestran desactivadas
  y la paleta no las ofrece.

**Archivos (tarea 1.5).**

- **Qué ruta se puede activar.** La de una fila de herramienta cuyo agente dijo sobre
  qué archivo actúa (la primera ubicación de la llamada) y que está dentro del
  proyecto. Una ruta de fuera se lee como texto: el lector solo lee bajo la raíz. No
  se adivina una ruta en el título de una herramienta ni en la prosa del agente.
- **El árbol nace plegado** y se pide la primera vez que la pestaña está al frente.
- **El lector muestra texto sin resaltado**, hasta 5.000 líneas, y dice cuántas
  quedan fuera. Los límites de la lectura son los del Editor: 2 MiB y UTF-8.
- **Seguir una ruta lleva el foco al lector.**

**Cambios en el escritorio (tareas 3.1 y 3.2).**

- **Cuándo pregunta.** Cuando la pestaña está al frente, cuando termina una herramienta
  de clase editar, borrar o mover (terminada o fallida), y con «Actualizar». Una
  pestaña que nadie mira no pregunta y se pone al día al volver al frente. Una orden
  de terminal que escribe archivos no la actualiza: el registro no dice que escribió.
- **Lo que no se contó no se muestra como cero**: «binario» o «sin contar».
- **El diff del archivo se lee bajo la lista**, con las líneas ajustadas al ancho. La
  línea `index …` no se muestra.
- **Lo que no tiene diff lo dice con una frase**: binario, contenido retenido por el
  nombre del archivo, sin punto de restauración, o igual que en el punto.
- **«Abrir en el editor» no se ofrece** para un archivo borrado ni para uno tocado
  fuera de la carpeta.
- **Mencionar** añade la ruta a lo que se está escribiendo, entre comillas si lleva
  espacios, y lleva el foco al compositor. No envía.
- **El selector de tramo** aparece cuando más de un tramo de la conversación tomó su
  propio punto. Se averigua leyendo el principio del registro de cada tramo, solo en
  una conversación que continúa otra y hasta doce tramos. **Hoy no llega a verse**:
  el daemon toma un punto por conversación y una continuación no toma el suyo. La
  prueba de navegador lo ejerce con un registro que sí tiene dos.

**Cambios y Registro en el teléfono (tarea 3.3).**

- **El «+» despliega sus entradas bajo la cabecera de la sesión**, no en una hoja
  inferior. Cada entrada abre su hoja a pantalla completa con «Volver a la sesión».
- **La sesión sigue montada bajo la hoja.** Al volver están la lectura, el borrador y
  la posición de antes de tocar el «+», y el foco vuelve a ese control.
- **Cambios es de solo lectura**: lista y diff. No abre editor ni menciona.
- **El lector de diff se extrajo** de la revisión del compañero a
  `MobileDiffReader.svelte`; la revisión y Cambios leen con el mismo.
- **Registro en el teléfono muestra los últimos 300 eventos** y dice cuántos hay en
  total. Lee cada línea como la pestaña del escritorio (`log-line.ts`).
- **El menú no lleva cuentas** («Cambios · 7 archivos»): pedirlas costaría una
  comparación por cada sesión que se abre.

**Tareas (tarea 4.1).**

- **«Quitar» un mensaje de la cola no se puede hacer hoy.** El daemon encola una
  instrucción y la envía al terminar el turno; no tiene método ni evento para
  retirarla. Darle esa capacidad es contrato nuevo (método, evento del registro
  apend-only, paridad en TUI, CLI y Android) y D6 no la decidió. La pestaña muestra
  la cola como se escribió y dice que se envía al terminar el turno, **sin control
  de quitar**: no se dibuja uno que no hace nada. El escenario «Un mensaje en cola
  se quita desde Tareas» queda sin prueba y la tarea 4.1, sin marcar.
- **La cuenta de la cabecera** suma los trabajadores que no han terminado, los otros
  participantes vivos y los mensajes en cola. Con cero no se dibuja.
- **La rama de un trabajador** es la del worktree que se le dio (`worktree/list`); un
  trabajador sin worktree, o con uno que el proyecto no lista, no dice rama.
- **«Detener» un trabajador** cancela el turno de su sesión (`session/cancel`), como
  «Cancelar» en el compositor, y solo se ofrece a uno en curso con sesión propia. En
  el escritorio no pide confirmación; detener al coordinador sí, como antes.
- **Los participantes** se listan con su estado; el otro se abre desde ahí. El
  selector de participante de la cabecera se retira con ella (tarea 4.2).
- **El equipo se sigue desde la sesión** (`lead/status` al conectar y con cada evento
  `lead_*`), para que la cuenta exista con el panel cerrado.

**La cabecera en una fila (tarea 4.2).**

- **Queda una fila**: avatar, título, estado y agente, duración y hora, y a la derecha
  buscar, la cuenta de tareas y «+». Bajo 1.000 px de cabecera cede la hora; bajo 760
  la duración; bajo 700 el avatar. El título se recorta con puntos suspensivos.
- **La pestaña «Sesión»** lleva «Añadir agente», «Cambiar perfil», el perfil de Forge y
  los detalles (carpeta, agente, identificador e inicio), ya sin desplegable.
- **El selector de participante se retira**: los participantes están en Tareas, cada
  uno con «Abrir sesión».
- **Medido a cuatro anchos** en la prueba de navegador: panel cerrado, con la cuenta,
  con la conversación en su mínimo junto al panel más ancho, y en la ventana mínima.

**Tareas en el teléfono (tarea 4.3).**

- **Trabajadores y cola, de solo lectura.** No lista participantes ni detiene al
  coordinador: el requisito del compañero nombra trabajadores y cola.
- **Detener un trabajador pide confirmación** con el diálogo compartido, que nombra
  la tarea y deja el foco en «Cancelar».
- **La cola se busca en los últimos 500 eventos** del registro, y la hoja lo dice
  cuando el registro tiene más. El daemon no ofrece la cola de otra forma.
- **Sin «Quitar»**, por lo mismo que en el escritorio.

**Catálogo y retirada (tarea 1.6).**

- Los textos del panel van en un solo bloque al final de cada idioma, bajo
  `panel.*`. Los tres de `conv.reading.*`, del conmutador que salió, se retiran.
- La carpeta `.meltemi/changes/panel-dividido` se retira. Su nota en
  `docs/plan-de-cambios.md` queda para el cierre (tarea 5.5): ese archivo lo edita
  quien ordena el plan. `segunda-ventana` aún dice que depende de ella.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| El panel deja la conversación demasiado estrecha | Mínimo de 420 px; si no cabe, se abre encima |
| Los acordes chocan con los de un método de entrada o del sistema | Están también en el menú y en la paleta; se documentan y se pueden cambiar en una propuesta futura de atajos |
| «Cambios» se lee como «lo que hizo el agente» | La nota fija dice que incluye lo de la persona |
| Un diff enorme congela la pestaña | Tope en el daemon y marca de truncado; `diff-que-se-deja-leer` trae la guarda completa |
| El teléfono queda sin la franja del coordinador | La hoja «Tareas» la sustituye en la misma entrega |

## Entregas

1. El panel, su menú y las pestañas Registro y Archivos, que no tocan el daemon.
2. `session/changes` y `session/diff`, con CLI y TUI. 3. La pestaña Cambios en
escritorio y teléfono. 4. Tareas y la cabecera en una fila. 5. Documentación.
