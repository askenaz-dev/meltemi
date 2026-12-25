# Design — herramientas-internas-del-agente

Maqueta: `docs/ux/mockups/meltemi-completo.html`.

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Una herramienta interna pasa sin preguntar en todos los modos salvo «Pregunta todo»? | **Sí** (D4). Preguntar por ella no protege nada y gasta la atención del comando siguiente |
| P2 | ¿Salir del modo plan del CLI cuenta como interna? El encargo lo da como ejemplo | **No**. Presenta un plan para que la persona lo apruebe: es una pregunta del agente, y esas las contesta una persona (D5). Entrar en modo plan sí, si la medida lo confirma |
| P3 | ¿La lista vive solo en el adaptador, sin archivo que la persona o un proyecto puedan ampliar? | **Sí** (D2). Un archivo sería una regla sin ruta ni comando, y un repositorio clonado podría traerla. Para lo demás está la propuesta `regla-por-herramienta` |
| P4 | ¿Un interruptor devuelve la pregunta, como `project-reads`? | **Sí** (D4). Quien no quiera esta concesión la apaga en su configuración, y un proyecto también puede |

## D1 — Interna es lo que solo organiza el trabajo del propio CLI

Una herramienta es interna cuando cumple las cinco condiciones:

1. No lee ni escribe archivos del usuario. El estado que el CLI guarda de sí mismo
   en su carpeta no cuenta.
2. No ejecuta comandos ni lanza procesos.
3. No sale a la red.
4. No cambia lo que el agente tiene permitido. Lo que descubra o prepare sigue
   pasando por el proxy, llamada a llamada.
5. Sus argumentos no nombran una ruta, un comando ni una dirección.

La quinta es la que se puede comprobar en cada petición, y el daemon la comprueba
(D4). Las otras cuatro se comprueban una vez por herramienta y por versión del
CLI, midiendo (D6).

**Alternativa descartada**: definirla por descarte, «lo que no es archivo, comando
ni red». Es lo que hace hoy `other`, y ahí caben las herramientas MCP.

## D2 — Lo afirma el adaptador, con una lista cerrada de nombres exactos

Cada adaptador de Meltemi lleva la lista de su CLI en una constante, junto a la
tabla que ya clasifica por nombre
(`core/meltemi-adapters/src/claude/mapping.rs:552-561`). La comparación es de
igualdad. No hay prefijos, patrones ni mayúsculas indiferentes. Una prueba fija la
lista y falla si crece sin su nota de medida.

El adaptador **no decide**. Sigue preguntando al proxy por toda llamada, porque
«una compuerta con una lista de herramientas sería una compuerta con una lista de
formas de saltarla» (`core/meltemi-adapters/src/claude/gate.rs:60-63`). Solo
añade un hecho a la petición.

El daemon no guarda nombres de herramientas de ningún proveedor (§5). Recibe un
hecho, «interna», y decide con él.

**Nada que el agente diga de sí mismo cuenta.** Un agente que habla ACP por su
cuenta escribe él mismo sus peticiones. El daemon honra la marca solo cuando el
piloto de la sesión es una capa que el catálogo declara `bundled`, que hoy son
los dos adaptadores propios (`core/meltemid/data/fleet-registry.toml:141, 166`).
De cualquier otro agente, la marca se ignora y la petición pregunta.

**Alternativa descartada**: la lista en el daemon, casando el título de la
llamada. El daemon aprendería nombres de un proveedor, y el título es texto para
mostrar: lleva el nombre y a veces un argumento
(`core/meltemi-adapters/src/claude/mapping.rs:346-355`).

**Alternativa descartada**: la lista en un archivo de configuración. Ver P3.

## D3 — Viaja como una marca junto a la clase, y la clase no cambia

La petición de permiso lleva `_meta.meltemi.internal: true` en su llamada. `_meta`
es el punto de extensión que ACP reserva, y los adaptadores ya escriben ahí bajo
la clave `meltemi` (`core/meltemi-adapters/src/claude/surface.rs:110-121`). La
clase de la llamada sigue siendo `other`.

**Alternativa descartada**: la clase `think` de ACP, que el protocolo define como
razonamiento o planificación interna. Dos razones. La clase es una pista para
elegir un icono, y cualquier agente la declara a su gusto. Y cambiar la clase de
`other` a `think` haría que un `deny` escrito para `other` dejara de alcanzar
estas llamadas: un `deny` conserva su alcance.

**Alternativa descartada**: que el gancho del adaptador conteste «permitido» sin
consultar. No habría decisión en el registro, «Pregunta todo» no preguntaría, y el
adaptador pasaría a tener opinión.

## D4 — Pasa después de las reglas y del modo, salvo en «Pregunta todo»

`Governance::decide` gana un paso, entre lo que el modo concede por lista y la
lectura contenida (`core/meltemid/src/governance.rs:175-203`):

1. `deny` escrito: se deniega. 2. Archivo de reglas o de configuración de
Meltemi: pregunta. 3. «Pregunta todo»: pregunta. 4. `allow` de la persona:
concede. 5. Lo que el modo concede por lista. 6. **Herramienta interna:
concede.** 7. Lectura contenida. 8. Pregunta.

El paso 6 concede cuando se cumple todo esto: el piloto es un adaptador de
Meltemi (D2); la petición trae la marca; no trae comando ni ruta alguna; y la
configuración no pide que pregunte. Una petición marcada que trae un comando o una
ruta se decide como lo que trae. Es la regla de `permisos-sin-ruido` D2: cuenta lo
que la petición trae, no lo que dice ser.

| Petición | Pregunta todo | Según tus reglas | Edita solo | Autónomo |
|---|---|---|---|---|
| Herramienta interna de la lista | pregunta | **pasa** | **pasa** | **pasa** |
| La misma, con un `deny` escrito que la alcanza | deniega | deniega | deniega | deniega |
| La misma, con `internal-tools = "ask"` | pregunta | pregunta | pregunta | pregunta |
| Marcada, pero con un comando o una ruta | pregunta | como comando o ruta | igual | igual |
| Marcada por un agente sin adaptador de Meltemi | pregunta | pregunta | pregunta | pregunta |
| Herramienta que el adaptador no conoce | pregunta | pregunta | pregunta | pregunta |
| Pregunta del agente a la persona | la contesta la persona en todos los modos |

En negrita, lo que cambia. «Sin preguntas», el modo de `modo-sin-preguntas`, la
concede por su propia regla y no necesita esta.

**Procedencia.** El registro anota la decisión con `internal` en el lugar de la
regla, como ya hace con `mode:semi` y `read:project`
(`core/meltemid/src/governance.rs:336-350`). La petición se anota antes, con su
título, así que el par dice qué herramienta fue y por qué pasó.

**El interruptor.** `[permissions] internal-tools = "ask"` devuelve la pregunta.
Basta con que lo pida uno de los dos archivos, el del usuario o el del proyecto,
como `project-reads`. Un proyecto puede restringir y no puede relajar.

**Los flujos con postura fija.** Explorar deniega todo y seguirá denegando
también esto. La autoría del método la concede, como ya concede la lectura.

**Sin cliente conectado.** La concesión ocurre antes de escalar, como la de una
regla. No espera a nadie.

**En «Pregunta todo».** La petición llega a la persona y la cola dice que es
interna (`internal: true` en la entrada), para que la superficie lo explique. No se
ofrece regla, por la razón de siempre: ahí ninguna regla concede.

## D5 — Lo que parece interno y no lo es

| Parece interno | Por qué pregunta |
|---|---|
| Lanzar un subagente | Arranca otro agente que hará llamadas propias, y gasta. Lo gobierna `delegacion-gobernada` |
| Cargar una skill | Mete instrucciones nuevas en el agente, y pueden venir del repositorio |
| Cualquier herramienta MCP | Es código de un tercero fuera del CLI. Su nombre no dice lo que hace |
| Las preguntas del agente a la persona | No piden permiso: piden una respuesta. Ya van por su propio camino (`core/meltemid/src/acp.rs:1194-1209`) |
| Salir del modo plan | Entrega un plan para que alguien lo apruebe. Concederla sola sería aprobar el plan sin leerlo (P2) |
| Consultar o detener un comando en segundo plano | El adaptador ya las clasifica como ejecución (`mapping.rs:556`) |
| Guardar notas o memoria en un archivo | Escribe un archivo |
| Una herramienta que el CLI estrenó la semana pasada | Nadie la midió. Lo desconocido pregunta |

Una herramienta MCP no puede entrar en la lista aunque su servidor la llame
`ToolSearch`, si el CLI antepone `mcp__<servidor>__` a todas. Es un supuesto
sobre el CLI: la tarea 1.2 lo mide antes de que nada se encienda.

## D6 — La lista se mide con el CLI real

| Adaptador | Herramienta | Estado |
|---|---|---|
| Claude | `ToolSearch` | Vista el 2026-12-19 con Claude Code 2.1.336: pide permiso, clase `other`, sin comando ni ruta. Falta observar que no toca nada (tarea 1.1) |
| Claude | La lista de tareas del CLI | Por medir: nombre exacto y efecto |
| Claude | Entrar en modo plan | Por medir |
| Claude | Salir del modo plan | Por medir. Recomendación: fuera de la lista (P2) |
| Codex | Ninguna | El adaptador solo releva dos aprobaciones, la de un comando y la de un cambio de archivos (`core/meltemi-adapters/src/codex/requests.rs:44-46`). Por medir con el CLI real que nada más llega |

Medir una candidata es: anotar la versión del CLI; hacer que el agente la use;
guardar la petición tal como llega al proxy; y observar el proceso mientras corre,
para ver qué archivos abre, qué procesos lanza y qué conexiones hace. Entra en la
lista si cumple D1 entera. La nota de la medida va a `docs/qa/` y la lista la cita.

Una versión nueva del CLI puede cambiar lo que hace una herramienta con el mismo
nombre. La lista vale para las versiones medidas, y `docs/agentes.md` las nombra.

## Pantallas

**La fila de la herramienta, en la conversación** (escritorio y Android). Donde
hoy dice «sin preguntar: lectura del proyecto», para estas dice:

> ToolSearch · sin preguntar: herramienta interna de Claude Code

**El menú de autonomía del compositor.** Cambian dos de los cuatro textos:

| Modo | Texto |
|---|---|
| Pregunta todo | También lo que tus reglas permiten y las herramientas internas del agente. |
| Según tus reglas | Leer el proyecto y las herramientas internas del agente pasan. Lo demás, lo que digan tus reglas. |
| Edita solo | Además, editar archivos del proyecto. *(sin cambio)* |
| Autónomo | Además, borrar y mover lo que se puede restaurar. Un comando sin regla sigue preguntando. *(sin cambio)* |

**La pregunta, en «Pregunta todo»** (compositor, bandeja y teléfono, que
comparten componente):

> **Claude Code quiere usar una herramienta interna**
> ToolSearch
> Organiza su propio trabajo: no toca tus archivos, no ejecuta comandos y no sale
> a la red.
> `1` Permitir una vez · `4` Rechazar

**TUI.** La bandeja dice `herramienta interna` junto al nombre. La conversación
dice `sin preguntar: herramienta interna`.

**CLI**, en inglés como el resto de su salida:

```
$ meltemi rules s-1
autonomy: rules · 1 rule
  1  allow tool execute, the command `npm test` and no other until this session ends
internal tools of the agent pass without asking
```

En «Pregunta todo» la última línea es `internal tools of the agent ask (manual)`.
Con el interruptor, `… ask (internal-tools = "ask")`. `meltemi permissions` añade
`internal tool` a la entrada.

Este cambio no produce avisos y no pide nada a la barra lateral ni a la franja.

## Lo que no se verificó

- La lista más allá de `ToolSearch`. No se midió qué herramientas de este tipo
  anuncia Claude Code 2.1.336, ni sus nombres.
- Que `ToolSearch` no toque nada. La nota del smoke lo dice por lo que la
  herramienta declara; nadie observó el proceso.
- Que el CLI anteponga el nombre del servidor a toda herramienta MCP, y que un
  gancho, un plugin o una skill no puedan registrar una herramienta con nombre
  propio. El código solo muestra que así llegaron las que se vieron
  (`desktop/ui/src/lib/event-words.ts:55`).
- Cómo llega una herramienta interna usada por un subagente. El gancho cubre toda
  llamada, pero no se midió con qué nombre.
- Codex con el CLI real.
- Si denegar las internas en explorar estorba al agente.
- macOS y Linux.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Una herramienta de la lista cambia de efecto en una versión nueva del CLI | La lista vale para versiones medidas; la conformidad de versión vigente avisa de una nueva; el interruptor la apaga |
| Una herramienta ajena llega con el nombre de una interna | Igualdad exacta; tarea 1.2 lo mide; la revisión independiente lo ataca |
| La marca concede algo con efecto | El daemon no la honra si la petición trae comando o ruta, ni fuera de un adaptador propio |
| Un adaptador falso en el `PATH` marca lo que quiera | No añade confianza: de ese mismo binario depende ya toda la compuerta |
| La persona no sabe qué pasa sin preguntar | Cada fila lo dice, el menú lo dice, `meltemi rules` lo dice y la lista está en la documentación |
| El texto de «Modos de autonomía» se modifica aquí y en `modo-sin-preguntas` | El segundo en archivarse parte del texto del primero |

## Entregas

1. La medida (grupo 1). No cambia el producto.
2. Motor y contrato (grupo 2). Ningún adaptador marca todavía: nada cambia.
3. Superficies (grupo 3). Dicen la procedencia cuando exista.
4. Revisión independiente (grupo 4). Sin ella no se abre la siguiente.
5. El adaptador afirma su lista (grupo 5). Aquí deja de preguntar.
6. Documentación y sesión real (grupo 6).

## Lo que la implementación precisó

**Motor (grupo 2).**

- «No trae comando ni ruta» se comprueba sobre todo lo que la llamada dice, no
  solo sobre lo que el motor ya leía. El paso concede cuando los argumentos son
  solo palabras: nombres de letras, cifras, `_` y `-`, separados por espacios y
  comas, con un `+` delante o unidos por dos puntos (`select:Read,Edit`,
  `+slack send`). Es una lista de lo que pasa y no de lo que se rechaza: una
  grafía en la que nadie pensó pregunta. Quedan fuera `/`, `\`, `.`, `~`, `$`,
  `%`, las comillas, el disco (`C:`), el puerto (`host:8080`) y la dirección
  (`https://…`, `ejemplo.com`).
- Se leen todos los argumentos, también los que el resto del motor deja fuera
  por ser «lo que la llamada escribe o dice» (`query`, `pattern`, `prompt`) y
  los que están más hondo de donde se buscan rutas. De una herramienta que no
  fuera lo que su marca dice, nadie sabe qué argumento es cuál.
- Un argumento que se llama como los agentes llaman a un archivo, a un comando o
  a una dirección (`path`, `file_path`, `paths`, `command`, `cmd`, `script`,
  `args`, `url`, `uri` y los demás que el motor ya conocía) pregunta, valga lo
  que valga y a cualquier profundidad.
- Una palabra que es el nombre de algo que hay en la raíz del árbol de la sesión
  pregunta: un nombre sin carpeta es un archivo donde trabaja el agente. Una
  búsqueda de `ToolSearch` por la palabra `docs` pregunta en un proyecto que
  tiene `docs/`. Lo mismo lo que va delante de dos puntos, que donde los
  archivos tienen flujos es el archivo al que pertenece el flujo.
- Lo que el motor no puede leer entero pregunta: argumentos sin nombres (un
  texto o una lista a secas), más de 128 textos, uno de más de 8192 bytes o más
  de ocho niveles.
- La llamada solo puede mostrar sus argumentos como texto. Con un cambio de
  archivo, un terminal, un enlace o un lugar (`locations`) se decide como lo que
  trae.
- La clase tiene que ser `other` o faltar. D3 dice que la clase no cambia; el
  motor lo exige: una llamada marcada que declara otra clase (`execute`,
  `fetch`, `edit`, `read`, `think`, `switch_mode`) se decide como esa clase.
- Sin árbol no hay concesión: si la raíz de la sesión no se resuelve, o no es
  una carpeta que exista, pregunta.
- La marca es el booleano `true` en `_meta.meltemi.internal` de la llamada. Un
  texto que diga «true», un número o el mismo nombre en otro sitio no lo son.
- «Sin preguntas» sigue concediendo por su propia regla y con su nombre. Cuando
  una persona pide parar el turno, decide el modo al que la sesión vuelve.
- Las pruebas de la tabla de D4 están en `core/meltemid/tests/internal_tools.rs`
  y no en `tests/governance.rs`, que comprueba los documentos de gobernanza de
  la comunidad. Las de cada camino en que el motor no puede saber están donde
  se leen los hechos, en `core/meltemid/src/permissions.rs`.
- El piloto es un adaptador de Meltemi cuando lo que se lanza es la capa que el
  catálogo declara `bundled`, y se sabe al resolver el agente de cada sesión. Un
  `agent.command` literal gana el lanzamiento aunque a su lado haya un `agent.id`
  de una entrada propia, y entonces la marca se ignora. Una entrada
  `[[fleet.custom]]` que toma el id de una propia tampoco lo es.
- Al continuar una conversación el catálogo se vuelve a leer, para el comando
  que va a correr y de la misma forma en que la sesión llegó a su agente. El
  registro de la sesión guarda el id configurado también cuando había un comando
  literal a su lado, y buscar ese id por su nombre encontraría la entrada y no
  el comando.
- El agente simulado gana dos líneas de guion: `INTERNAL: <palabras>` pide una
  herramienta sin clase que él mismo marca como interna, e
  `INTERNAL-QUESTION: <palabras>` hace lo mismo sin opción de rechazo.
- El interruptor alcanza también a los flujos con postura fija: la autoría del
  método concede una interna solo si nadie pidió la pregunta. Un valor que no es
  `"allow"` ni `"ask"` deja un diagnóstico y no cambia nada en ninguna
  dirección: ni pide la pregunta ni la quita. «Sin preguntas» no lo lee, igual
  que no lee `project-reads`: concede por su propia regla.
- El contrato gana dos campos aditivos, no uno. `internal` en la entrada de la
  cola, y `internalTools` en el resultado de `permission/rules`, que es de donde
  la CLI saca su línea: `pass`, `ask_manual`, `ask_config` o `ask_agent`. El
  último es una razón que este diseño no nombraba: a la sesión no la pilota un
  adaptador de Meltemi, así que ninguna marca se honra. Cuando valen varias se
  dice la que seguiría valiendo si se quitaran las otras: primero el agente,
  luego la configuración, luego el modo. Ausente nunca significa que pasan, y un
  flujo de postura fija no lo dice.
- La entrada dice `internal` también cuando la pregunta vuelve por el
  interruptor, no solo en manual: quien pidió que le pregunten sabe por qué se
  le pregunta. No lo dice de una pregunta del agente, ni de una petición que
  trae más que palabras, ni de la marca de un agente sin adaptador propio.

**Superficies (grupo 3).**

- La pregunta numera sus respuestas como todas las demás, por su posición. Sin
  regla que ofrecer son `1` Permitir una vez y `2` Rechazar, no `1` y `4`.
- La superficie presenta una petición como interna solo cuando el daemon lo
  dice y la entrada no trae comando, ruta, cambio ni aviso de que gobierna. Nada
  de lo que la petición diga de sí misma se lee para eso.
- En inglés: «{agente} wants to use an internal tool», «It organises its own
  work: it does not touch your files, run commands or reach the network.» y
  «not asked: an internal tool of {agente}». El menú: «Also what your rules
  allow and the agent's internal tools.» y «Reading the project and the agent's
  internal tools pass. The rest, as your rules say.»
- El teléfono no decía ninguna procedencia en la actividad de la sesión. Ahora
  dice la de una herramienta interna, junto al título de la llamada y con el
  nombre del agente. Las demás procedencias siguen sin decirse allí.
- Los dos textos del menú salen del mismo catálogo en el compositor, en el
  lanzador y en el teléfono, así que cambian en los tres.
- TUI: el símbolo es `◇`, con gemelo ASCII `<>`, y nunca va sin su palabra. La
  bandeja lo pone tras el nombre de la petición, antes del tiempo de espera. La
  conversación lo pone al principio de la línea de la decisión, en vivo y al leer
  el historial: `◇ sin preguntar: herramienta interna`, en inglés
  `◇ not asked: internal tool`. Las demás decisiones conservan la línea que
  tenían. Los textos de la lista de autonomía de la TUI no cambian.
- CLI: `meltemi rules` dice la línea al final, después de la pista de `forget`
  cuando la hay. A las tres frases del diseño se suma la de la razón nueva:
  `internal tools of the agent ask (no adapter of Meltemi's own pilots this
  agent)`. Contra un daemon que no lo dice no imprime nada.
- CLI: `meltemi permissions` lo dice en una línea propia bajo la petición,
  `internal tool: it only organises the agent's own work`, y no en la fila del
  título. El título lo escribe el agente, y en una línea aparte ninguna palabra
  suya puede hacerse pasar por la marca. Con `--json` las dos salidas son las
  del daemon, con `internalTools` e `internal`.
- En la bandeja de la TUI la marca sí comparte fila con el título, como pide el
  diseño. Un título que imitara la marca no se impide: queda como riesgo para la
  revisión del grupo 4. El campo `internal` es lo que dice la verdad.
- El escenario de navegador (`npm run test:decisions-ui`) recorre el escritorio y
  el teléfono sobre un daemon simulado: una interna concedida, que dice su
  procedencia en la fila y en la actividad del teléfono, y una que espera en
  «Pregunta todo». También una herramienta que se llama a sí misma interna sin
  que el daemon lo diga, y un comando que llega con la marca: ninguna de las dos
  se presenta como interna. No corre en CI, como los demás escenarios de
  navegador; las pruebas de Rust comprueban que sus testigos siguen ahí.

**Lo que cambió la revisión independiente (grupo 4).** La nota es
`docs/qa/2026-12-24-herramientas-internas-revision.md`. Donde lo de abajo contradice
algo escrito más arriba en esta sección, vale lo de abajo.

- La comprobación del daemon es defensa en profundidad, no la definición de
  interna. La definición es la lista cerrada del adaptador, que conoce la
  herramienta y sus argumentos. El daemon no conoce ninguna y solo rechaza lo que
  no podría serlo, así que su lectura es estricta y genérica.
- La llamada tiene que describirse: un título que no esté vacío y un `rawInput`
  que sea un objeto, aunque esté vacío. Una actualización que solo se refiere a una
  llamada anunciada antes pregunta.
- La clase tiene que ser `other` tal como llegó. Sin clase, pregunta. Una clase
  que el protocolo no conoce llega al daemon como `other`, porque así la lee su
  biblioteca: eso no se ve desde el daemon y queda anotado en la nota.
- `locations`, `content` y `rawOutput` tienen que faltar. Tampoco vale una lista
  vacía, que es lo que queda de una lista cuyos elementos el protocolo no supo
  leer. Lo que la biblioteca del protocolo descarta entero antes de que el daemon
  tenga la llamada no se ve.
- Los argumentos tienen que ser planos: solo textos, números y valores de sí o no
  en el primer nivel. Una lista o un objeto como valor pregunta, y también `null`.
- Ningún argumento puede llamarse como se llama a un comando, una ruta o una
  dirección. La lista está en un solo sitio (`TELLING_STEMS` y `TELLING_NAMES`,
  en `core/meltemid/src/permissions.rs`): basta con que el nombre contenga `path`,
  `file`, `dir`, `folder`, `command`, `cmd`, `script`, `shell`, `exec`, `arg`,
  `url`, `uri`, `host` y otros, o que sea `output`, `input`, `from`, `to`, `run`,
  `code`, `pid`, `signal` y otros, en singular o en plural. Peca de preguntar: un
  argumento llamado `report` pregunta.
- El título pasa la misma lectura de palabras que los textos.
- Cada palabra del título y de los argumentos se busca en la raíz del árbol
  después de cortar por espacio, coma, más y dos puntos. Pregunta la que es el
  nombre de una entrada de la raíz, con o sin su extensión y con cualquier
  capitalización, y la que es un nombre reservado de dispositivo (`NUL`, `CON`,
  `COM1`). Esto sustituye a la búsqueda del texto entero.
- Las palabras con forma de esquema (`shell:startup`, `env:USERPROFILE`) y los
  verbos (`{"action":"delete"}`) pasan la lectura del daemon, que no las distingue
  de `select:Read` sin aprender la sintaxis de una herramienta. Se detienen en el
  adaptador, que marca una llamada solo si sus argumentos tienen la forma medida.
- Un `deny` escrito cuyo `tool` es el título exacto de la llamada hace que
  pregunte. No deniega: una regla nombra una clase, y no se inventa una
  denegación por título.
- El piloto es propio solo si se cumplen dos cosas: su id lo declara `bundled` el
  catálogo compilado en el daemon, y lo que se ejecuta es el archivo de esa
  entrada en la carpeta del propio daemon, con sus argumentos. Un catálogo que
  nombra un archivo de configuración puede seguir fijando comandos, pero no hace
  propio a nadie. Esto sustituye a «la capa que el catálogo declara `bundled`».
- La configuración de una calle que se continúa es la de su proyecto, igual que
  sus reglas. Antes se leía de la carpeta de la calle y se perdía el interruptor,
  y también `project-reads`, que ya se perdía antes de este cambio.
- El interruptor falla cerrado. Solo `"allow"` deja la concesión. `"ask"` con
  cualquier capitalización pregunta; cualquier otro valor, sea texto o no,
  pregunta y deja un diagnóstico, sin descartar el resto del archivo.
  `internal_tools` es un alias, y `project_reads` también. Una grafía que
  claramente es este ajuste (`internal-tool`, `internalTools`, o la clave bajo
  `[permission]`) se lee como él y se dice. Esto sustituye a «un valor
  desconocido no cambia nada».
- El paso contesta solo con la opción de permitir una vez. Si la petición no la
  ofrece, pregunta.
- Una regla escrita cuyo `tool` es `internal`, o una de las formas `mode:` y
  `read:`, no se carga y deja un diagnóstico. Un título que se lee como una de
  ellas no da nombre a una herramienta. Las superficies leen la procedencia por
  su forma entera: una regla que nombra un comando o una ruta es una regla.
- En «Sin preguntas» una herramienta interna se anota como `mode:full` y entra en
  la cuenta del tramo. Es lo que se quiere.
- `internalTools` gana el valor `deny`, para cuando lo que rige la sesión deniega
  toda herramienta sin clase, y se dice también de un flujo de postura fija. Un
  cliente lee un valor que no conoce como desconocido y no muestra nada. Cuando
  valen varias razones se dice primero la configuración y después el agente: la
  primera se ve en cualquier agente y es la que una persona puede cambiar.
- En la bandeja de la TUI la marca va antes de la clase y del título, y los dos
  se dibujan con el símbolo de la marca escapado. Esto sustituye a «tras el
  nombre de la petición».
- En el teléfono la procedencia es un elemento propio, con un icono, bajo la
  llamada. La razón de un fallo, que escribe el agente, se dice como razón:
  «falló: …».
- La prueba de extremo a extremo que hacía propio al agente simulado con un
  catálogo de archivo se retiró. Ese agente pregunta siempre. El camino en que la
  marca se honra se recorre con el adaptador real junto al daemon y el proveedor
  simulado (grupo 5).

**El adaptador (grupo 5).**

- La lista está en `core/meltemi-adapters/src/claude/internal.rs` y son dos
  nombres: `ToolSearch` y `EnterPlanMode`, medidos con Claude Code 2.1.336. Se
  comparan con el nombre de la herramienta tal como lo da el gancho, por
  igualdad: nunca con el título, con un prefijo ni sin distinguir mayúsculas.
- Un nombre de la lista no basta. El adaptador marca la llamada solo si sus
  argumentos tienen la forma medida, y ninguna otra:
  - `ToolSearch`: un `query` que es un texto y, si acaso, un `max_results` que es
    un entero no negativo. Ningún otro argumento. El `query` solo trae letras y
    dígitos ASCII, guion bajo, coma, más, guion y espacio, con un `select:` como
    mucho y solo al principio. Una consulta con letras acentuadas o de otro
    alfabeto no es lo que se midió, y pregunta.
  - `EnterPlanMode`: ningún argumento, sea porque no llega ninguno o porque llega
    un objeto vacío.
- La petición marcada lleva el nombre de la herramienta como título, la clase que
  la herramienta ya tenía (`other`), sus argumentos tal como llegaron y la marca.
  No lleva lugares ni nada que mostrar: el daemon pregunta por una llamada
  marcada que traiga cualquiera de los dos. Sin argumentos, `rawInput` viaja como
  objeto vacío, porque el daemon exige que la llamada se describa.
- La llamada que no se marca viaja igual que antes de este cambio, con sus
  argumentos mostrados.
- El módulo de la lista construye peticiones y no decide nada. La respuesta al
  CLI sigue saliendo de lo que decidió el proxy, con marca o sin ella.
- La prueba que fija la lista lee la nota de la medida y falla si la lista y la
  tabla de la nota dejan de nombrar las mismas herramientas.
- El adaptador de Codex declara una lista vacía. Su prueba recorre las dos
  aprobaciones que releva y comprueba que ninguna petición lleva la marca ni
  datos de extensión.
- El camino en que la marca se honra se recorre con el binario real del daemon,
  arrancado en un extremo, unos datos y una configuración propios de la prueba, y
  con el adaptador real en su carpeta (`e2e_herramientas_internas_adaptador`).
  «Junto al daemon» es un hecho del proceso que corre, y un daemon dentro del
  proceso de la prueba no lo tiene. La prueba le da al daemon un `PATH` sin
  ninguna carpeta que tenga otro `meltemi-claude-acp`, porque lo instalado por el
  usuario tiene precedencia y ese no sería el propio, ni ninguna que tenga el CLI
  del proveedor.
