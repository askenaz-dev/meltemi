# Design — flota-en-arbol

Maqueta: `docs/ux/mockups/meltemi-completo.html`.

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿«Configuración» es el nombre único de cuenta, perfil y suscripción? | **Sí**. «Cuenta» ya nombra la cuenta Meltemi y «perfil», el de Forge (D2) |
| P2 | ¿La carpeta por defecto del CLI aparece como una configuración más, «Predeterminada»? | **Sí**. Toda sesión corre con una configuración, y lo que cuelga de ella tiene un solo sitio (D3) |
| P3 | ¿El identificador se deriva del nombre y no cambia al renombrar? | **Sí**. Nombra la carpeta donde el CLI inició sesión; moverla sería tocarla (D4) |
| P4 | ¿El agente al que solo le falta su CLI oficial va con lo no instalado? | **Sí**. Quien no instaló Codex no tiene un Codex a medias (D6) |

## D1 — La flota es un `treegrid` de dos niveles

Nivel 1: los agentes instalados, en el orden del catálogo, y al final dos grupos,
«Sin instalar» y, si hace falta, «Sin agente en el catálogo». Nivel 2: las
configuraciones de un agente, o los agentes de un grupo. Tres columnas: nombre,
estado y acciones. Por eso es `treegrid` y no `tree`: cada fila tiene celdas.

| Tecla | Efecto, con el foco en una fila |
|---|---|
| ↓ ↑ | Fila visible siguiente o anterior |
| → | Plegada: despliega. Desplegada: baja a su primera hija |
| ← | Desplegada: pliega. Hija: sube a su madre |
| Inicio, Fin | Primera y última fila visible |
| Intro | Abre el panel de detalle de la fila |
| Tab | Recorre los botones de la fila y después sale del árbol |

El árbol es una sola parada de tabulador. Cada fila anuncia su nivel, su posición y
si está desplegada (`aria-level`, `aria-posinset`, `aria-setsize`, `aria-expanded`).

`flota-por-suscripcion` (D3) exigió que la relación se dijera con palabras y no con
la sangría. Se conserva: el nombre accesible de una configuración dice de qué agente
es. Ese cambio dejó una pregunta abierta: plegar por defecto «escondería justo lo
que esta change destapa». Respuesta: **un agente instalado nace desplegado**, y lo
que la persona pliega se recuerda en las preferencias de la interfaz.

El recorrido vive en un módulo puro, con su prueba; `barra-de-trabajo` puede usarlo
en la barra lateral. **Alternativa descartada**: una tabla con un grupo de filas por
agente. `flota-por-suscripcion` ya la descartó, y no da plegado ni nivel anunciado.

## D2 — Una palabra en pantalla: «configuración»

Hoy el catálogo de mensajes usa cuatro: «suscripción» (`messages.ts:251-254, 643,
1143`), «perfil» (`:259, 628, 740`), «cuenta» (`:700`) y «vínculo» (`:673-676`). Dos
ya son de otra cosa: «Cuenta Meltemi» (`:9`) y «Perfil Forge» (`:65`). Y una clave
de API no es una suscripción. «Configuración» es la palabra del análisis y cabe en
los tres casos. En inglés, «configuration».

Choca con tres rótulos de la propia Flota, que cambian: «Configurado» pasa a «Agente
de este proyecto»; «Configurar» desaparece, porque Intro abre el detalle; «Ver cómo
configurarlo» pasa a «Cómo instalarlo». El archivo se nombra siempre `config.toml`.

Rige en toda vista que nombra el nodo: Flota, compositor de sesión nueva, lista de
sesiones, consumo, carrera y Ajustes. Una prueba lee los dos catálogos y falla si un
mensaje lo nombra con otra palabra.

El contrato no cambia: `subscription/link`, `[[fleet.profile]]`, `profile`.
**Alternativa descartada**: renombrarlo. Rompe clientes y guiones por algo que la
persona no ve.

## D3 — «Predeterminada» es la primera configuración de cada agente

Una sesión que nombra solo el agente corre con la carpeta que el CLI usa cuando no
se le indica otra. Hoy eso no tiene fila: es el propio agente. El árbol la dibuja
como primera hija. No es un registro nuevo: cada superficie la pinta a partir de la
fila del agente, y su identificador es el del agente. No se renombra ni se quita.

**Alternativa descartada**: que la fila del agente haga de configuración. Mezcla lo
que es del agente (instalado, capas) con lo que es de una cuenta (sesión iniciada,
harness), y deja a `configuracion-con-lo-suyo` con dos sitios para lo mismo.

## D4 — Nombre libre, identificador derivado en el daemon

El nombre admite de 1 a 60 caracteres, sin saltos de línea. Se guarda en una clave
nueva y opcional del perfil, `label`. Sin ella, el perfil se llama como su
identificador: nada escrito antes cambia.

El identificador sale del nombre: minúsculas; las letras con tilde, diéresis o
virgulilla pierden el signo; lo que no sea letra de la a a la z o cifra pasa a un
guion; los guiones seguidos se funden y los de los extremos se quitan; 40 caracteres
como mucho. «Test» da `test`. «Cuenta del trabajo» da `cuenta-del-trabajo`. Si no
queda nada, `config`. Si está ocupado por un agente o por otra configuración, `-2`.

Un nombre reservado por Windows (`con`, `nul`, `aux`, `prn`, `com1`…) cuenta como
ocupado. Hoy `con` pasa la validación (`subscriptions.rs:37-45`). Dos
configuraciones del mismo agente no pueden llamarse igual; entre agentes, sí.

**Una sola fábrica, en el daemon.** `subscription/link` acepta `label`, y `name`
pasa a ser opcional. Con `dryRun` contesta el identificador que usaría y si
reutiliza una carpeta que quedó de antes, sin crear nada; el formulario lo muestra
mientras la persona escribe. **Alternativa descartada**: derivarlo también en
TypeScript. Dos reglas pueden divergir; `permisos-sin-ruido` (D5) descartó lo mismo.

**Renombrar cambia el nombre y nada más.** Verbo nuevo `subscription/rename`. El
registro de las sesiones cita el identificador, y en la carpeta está la sesión que
el CLI inició. El almacén escribe hoy el nombre entre comillas, sin escapar
(`subscriptions.rs:109-114`); el nombre libre pasa por el serializador de TOML. Sin
dependencia nueva: la tabla de letras con signo es propia y corta.

## D5 — El rehúso dice su motivo como dato

El error 2005 trae hoy dos frases en inglés. Gana `data.subscriptionRefused` con
`reason` y, cuando aplica, `field`, como `candidates` y `leverRefused` en
`error.schema.json`. Motivos: `label_empty`, `label_too_long`, `label_invalid`,
`label_taken`, `name_invalid`, `name_taken`, `context_var_required`,
`context_var_invalid`, `agent_unknown`, `hand_written`, `not_found`. La superficie
pone la frase en su idioma junto al campo, enlazada con `aria-describedby`, y marca
el campo con `aria-invalid`. Un motivo que no conoce se muestra con el texto del
daemon, en el mismo sitio. El botón de enviar no nace desactivado: se valida al
pulsar. Lo escrito se conserva.

## D6 — Lo no instalado, plegado

Va al grupo «Sin instalar» todo agente cuyo CLI oficial, o su único binario, no está
en el equipo: los estados `not_detected` y `cli_missing`. Arriba se quedan `ready`,
`adapter_missing` y `not_launchable`: cosas que la persona tiene y hay que arreglar.
El grupo nace plegado y dice cuántos son. Sin ningún agente instalado nace
desplegado, para que la pantalla no quede muda.

## D7 — Las capas son detalle técnico

El panel de un agente abre con una frase que dice cómo lo maneja Meltemi, una línea
por capa con glifo y palabra, sin rutas, y el nivel con su verificación, que
`integration-levels` pide a la vista. Debajo, «Detalle técnico», plegado: MCP,
origen, identificador y la ruta de cada capa. Una ruta se muestra entera, se corta
solo después de un separador y se copia con un botón.

El remedio de una capa que falta y la nota legal **no** se pliegan: las specs vivas
los piden junto al estado («Remedio por capa accionable en todas las superficies»,
«Estatus legal de la ruta de integración sin maquillaje»). La fila no muestra la
versión del CLI: la detección no ejecuta nada. La maqueta del análisis la pintaba.

## D8 — El sitio de lo que cuelga

| Sitio | Qué muestra este cambio | Quién lo llena |
|---|---|---|
| Celda «Estado» de una configuración | «Cuenta», o «Escrita a mano» | El tipo declarado: `configuracion-con-lo-suyo`. La sesión iniciada: `entrar-desde-la-flota` |
| Panel, «Acceso» | El tipo y el comando para iniciar sesión, con «Copiar» | El botón y el estado: `entrar-desde-la-flota`. La clave: `configuracion-con-lo-suyo` |
| Panel, «Harness» | «Usa el harness de {agente}», con enlace | `configuracion-con-lo-suyo` |
| Panel, «Valores por defecto» | Modelo y esfuerzo, si el perfil los declara; solo lectura | `configuracion-con-lo-suyo` |
| Formulario, «Acceso» | Un texto fijo: «Cuenta» | La elección: `configuracion-con-lo-suyo` |

`fleet/list` gana `origin` en cada configuración: `managed` (creada desde Meltemi),
`user` (escrita en el `config.toml` del usuario) o `project` (la declara el
repositorio). Solo la primera se renombra y se quita desde una superficie. Hoy la
interfaz ofrece «Desvincular» en todas y el daemon rehúsa las demás
(`Fleet.svelte:419-424`, `server.rs:3154-3164`).

## D9 — TUI y CLI: el mismo árbol, en texto

La Flota de la TUI es una lista sin cursor, y sus verbos van por la paleta
(`tui/src/shell/state.rs:597-614`). Se conserva así. Cambia lo que pinta: cada
agente con sus configuraciones debajo, con rama dibujada y su gemelo ASCII, y una
línea «sin instalar (8)» que una tecla anunciada en el pie despliega. La paleta
captura `<agente> <nombre libre>`, muestra el identificador antes de confirmar y
gana `rename`. El rehúso se dice en el idioma del shell.

`meltemi fleet` agrupa igual en su salida humana, que sigue en inglés; `--json` no
cambia de forma. `link <agente> <nombre…>` acepta espacios y mayúsculas, con `--id`
para fijar el identificador y `--dry-run` para verlo. Nuevo `rename <id> <nombre…>`.

## D10 — Android: el nombre, y ningún destino nuevo

El compañero muestra el identificador junto al agente en la cabecera de la sesión y
en cada permiso (`Mobile.svelte:668, 737`). Pasa a mostrar el nombre: `session/list`
gana `profileLabel`, que el daemon resuelve al listar. Si la configuración ya no
existe, se muestra el identificador.

No gana un destino de flota: su spec lo limita a cuatro verbos, `mobile-nav.ts` lo
sostiene con una prueba, y crear una configuración termina en un inicio de sesión en
el equipo, que el teléfono no puede hacer.

## Pantallas

**1. Flota.** Cabecera: «2 agentes instalados · 3 configuraciones» y «Refrescar la
detección».

| Fila | Estado | Acciones |
|---|---|---|
| ▾ **Claude Code** · CLI oficial y adaptador incluido · Agente de este proyecto | ● Listo | «Añadir configuración» |
| &nbsp;&nbsp;Predeterminada · la carpeta propia del CLI | Cuenta | «Usar» |
| &nbsp;&nbsp;Trabajo | Cuenta | «Usar» |
| &nbsp;&nbsp;equipo-b | Escrita a mano | «Usar» |
| ▸ **Codex CLI** · 2 configuraciones | ▲ Falta el adaptador | «Cómo arreglarlo» |
| ▸ **Sin instalar** | 8 | |
| ▸ **Sin agente en el catálogo** | 1 | |

En «Sin instalar», cada agente lleva «Cómo instalarlo». En «Sin agente en el
catálogo», cada fila dice «apunta a `{id}`, que no está en el catálogo». Nombre
accesible de una configuración: «Trabajo, configuración de Claude Code, cuenta».
«Usar» abre el compositor de una sesión nueva con ella elegida; no se llama «Iniciar
sesión», que es lo que hará `entrar-desde-la-flota`.

**2. Nueva configuración.** Diálogo «Nueva configuración de Claude Code».

- «Nombre», con el ejemplo «Trabajo». Debajo: «Como quieras llamarla. Identificador:
  `trabajo`». Si reutiliza una carpeta: «Ya hay una carpeta con este identificador,
  de una configuración anterior. Se reutiliza, con la sesión que tuviera».
- Solo en un agente sin variable declarada: «Variable de carpeta del proveedor», con
  «La que su documentación indica para cambiar la carpeta de la cuenta».
- «Acceso: cuenta. El CLI inicia sesión en una carpeta propia de esta configuración».
- «Crear» y «Cancelar».

Errores, junto a su campo: «Escribe un nombre.» · «El nombre admite hasta 60
caracteres.» · «El nombre no puede tener saltos de línea.» · «Claude Code ya tiene
una configuración llamada «Trabajo».» · «Escribe la variable que el proveedor
documenta.» · «La variable va en mayúsculas, con cifras y guiones bajos, y no
empieza por MELTEMI_.» Junto al botón: «Ese agente ya no está en el catálogo.
Refresca la detección.» · «No se pudo crear: {detalle}».

Al crear, avisa: «Configuración «Trabajo» creada». El foco va a su fila.

**3. Panel de un agente.** Nombre y estado. Frase, según el caso: «Meltemi maneja
Claude Code con un adaptador propio, incluido en la instalación. El CLI oficial es
el tuyo.» · «{Agente} habla ACP por sí mismo: Meltemi lanza su CLI.» · «Agente
declarado por ti en `config.toml`.» Capas: «● CLI oficial · presente», «● Adaptador
de Meltemi · incluido». Nivel: «Nivel 2 · verificado con 2.1.336». Si falta algo: el
remedio, su comando con «Copiar» y la nota legal. Después «Detalle técnico»,
«Harness» y «Refrescar la detección».

**4. Panel de una configuración.** «Trabajo · configuración de Claude Code» y
«Cambiar nombre». Secciones «Acceso», «Harness» y «Valores por defecto» (D8).
«Detalle técnico»: identificador, variable y origen: «Creada en Meltemi», «Escrita a
mano en tu `config.toml`» o «Declarada por este proyecto». Al final, «Quitar». En
una que no creó Meltemi no hay «Cambiar nombre» ni «Quitar»: «Se cambia y se quita
en ese archivo».

**5. Quitar.** Diálogo «Quitar «Trabajo»»: «Deja de aparecer en la flota. La carpeta
con la sesión del CLI no se borra». «Quitar» y «Cancelar». Después avisa:
«Configuración «Trabajo» quitada. Su carpeta queda en {ruta}».

**6. Estados vacíos.**

| Estado | Mensaje | Acción |
|---|---|---|
| Ningún agente instalado | «Ningún agente instalado. Meltemi maneja los CLI oficiales que ya tienes.» | «Refrescar la detección»; «Sin instalar» abierto |
| Agente con solo la predeterminada | Última hija: «Añade otra: la del trabajo, una personal.» | «Añadir configuración» |
| Catálogo vacío | «El catálogo no trae ningún agente.» | «Refrescar la detección» |

**7. TUI.**

```
registro 2026-10-28 — 2 agentes instalados, 8 sin instalar

● Claude Code   claude-code   L2 verif L2 2.1.336   listo · agente de este proyecto
  ├ Predeterminada              cuenta
  ├ Trabajo (trabajo)           cuenta
  └ equipo-b                    escrita a mano
▲ Codex CLI     codex-cli     L2 sin verificar       falta el adaptador
○ sin instalar (8): Gemini CLI, GitHub Copilot CLI, Cursor CLI…   [i] desplegar
```

**8. CLI.** `meltemi link claude-code Cuenta del trabajo` contesta
`created "Cuenta del trabajo" (cuenta-del-trabajo) for claude-code` y cómo iniciar
sesión.

## Lo que no se verificó

- «Ocho de diez dicen no detectado» sale de la captura del mantenedor. El registro
  trae diez entradas; cuántas detecta cada equipo no se midió.
- Que crear una carpeta `con` falle en Windows. Se trata como reservada sin probarlo.
- El árbol con un lector de pantalla. NVDA y VoiceOver se prueban en la tarea 5.3.
- Que 268 px basten para el panel cuando `configuracion-con-lo-suyo` lo llene.
- La tecla de la TUI para desplegar. `i` es un ejemplo: se elige una libre.

Tras la implementación (2026-12-24) sigue sin verificarse:

- El árbol con un lector de pantalla, y el foco dibujado en las celdas en
  WKWebView y WebKitGTK: las pruebas de navegador corren en Chromium.
- El recorrido con la instalación real, un CLI con sesión iniciada y el teléfono
  (tarea 5.2). Ninguna prueba ejecuta un CLI de agente ni inicia sesión.
- Las pruebas en macOS y Linux: los gates se corrieron en Windows.
- Que una carpeta `con` falle al crearse en Windows: se evita sin probarlo.

## Lo que la implementación precisó

Lo que el diseño no decía y hubo que decidir al escribir el código. Nada de esto
cambia una decisión de arriba.

**Contrato y daemon (grupo 1)**

- **El nombre se guarda sin los espacios de los extremos**, y un nombre con
  cualquier carácter de control se rehúsa (`label_invalid`): el tabulador y el
  escape, además del salto de línea. Un salto de línea al final no se recorta en
  silencio: se rehúsa.
- **Un nombre igual a su identificador no se escribe dos veces.** `label` solo se
  guarda cuando difiere de `name`; un vínculo de un cliente anterior deja el mismo
  archivo que antes.
- **Las marcas diacríticas combinantes se descartan** al derivar el identificador:
  «n» seguida de U+0303 da `n`, como «ñ». La tabla de letras con signo cubre el
  latín de Europa; una letra que no está en ella pasa a guion, como cualquier otro
  carácter.
- **El sufijo cabe en los 40 caracteres.** Si el identificador está ocupado y ya
  mide 40, se recorta lo justo para que `-2` entre.
- **Un nombre reservado por Windows se rehúsa también como identificador
  explícito** (`name_invalid`), en las tres plataformas: el directorio de datos de
  un equipo puede leerse desde otro.
- **`label_taken` compara nombres visibles.** Un perfil sin `label` se llama como
  su identificador, así que «trabajo» choca con el perfil `trabajo` del mismo
  agente aunque ninguno de los dos tenga `label`.
- **Renombrar mira el perfil que rige.** Si un perfil escrito a mano pisa por
  nombre a uno del almacén, `subscription/rename` rehúsa con `hand_written`: el
  nombre que se vería es el del archivo del usuario.
- **Un perfil declarado por un proyecto no se ve al renombrar ni al desvincular**:
  esos verbos no reciben proyecto y contestan `not_found`. Las superficies no los
  ofrecen para ese origen.
- **`fleet/list` gana también `contextVars`** en cada fila de perfil: los nombres
  de las variables que fija, nunca un valor. El panel de una configuración pide su
  variable (Pantallas 4) y, cuando el agente no declara ninguna, solo el perfil la
  sabe. `authContextVar` no servía: su presencia dice que la fila es vinculable.
- **La consulta devuelve también el gesto de inicio de sesión**, con la ruta que
  tendría la carpeta. Es la misma respuesta que la creación, con `dryRun: true`.
- **Un motivo, un campo o un origen que el cliente no conoce se lee como
  «desconocido»**, no como un error de formato: los tipos Rust del contrato llevan
  una variante `Unknown` que nunca se envía. Así un daemon más nuevo no rompe el
  catálogo ni el error de un cliente anterior.
- **Un cliente nuevo contra un daemon anterior**: una petición con `label` y sin
  `name` no es un vínculo para ese daemon, que la rehúsa sin crear nada. Un daemon
  anterior ignoraría `dryRun`; por eso ninguna superficie envía `dryRun` con `name`
  sin haber comprobado antes que el daemon entiende la consulta (tarea 3.3).
- **El error del puente de escritorio** lleva `candidates` y `subscriptionRefused`
  en una sola caja (`RefusalPayload`), aplanada al serializar: la forma que ve la
  interfaz no cambia y el tipo no crece.
- **`subscription/rename` entra en las dos paletas con la tarea 1.4**, porque la
  prueba de paridad no deja un método sin casa: la del escritorio lo invoca desde
  ese momento y la del terminal lo anuncia como reservado hasta la tarea 3.2.

**Escritorio (grupo 2)**

- **Un agente sin su CLI que tiene configuraciones se queda a la vista**, en el
  primer nivel, con las suyas debajo y sin predeterminada: en el grupo plegado
  esconderían lo que la persona escribió, y el árbol es de dos niveles (D1).
- **El grupo «Sin instalar» tiene dos memorias**: plegado o desplegado cuando hay
  algún agente instalado, y cuando no hay ninguno. Así nace desplegado en una
  pantalla vacía aunque la persona lo plegara teniendo agentes (D6).
- **La cabecera cuenta todas las configuraciones a la vista**, las predeterminadas
  incluidas, como la maqueta. La fila que invita a añadir no cuenta.
- **La marca de plegado no es un control.** Es para el puntero: el teclado pliega
  con las flechas y la fila dice si está desplegada. Los botones de una fila solo
  entran en el orden de tabulación mientras su fila tiene el foco; la prueba que
  prohíbe sacar un control de ese orden gana una segunda excepción, estrecha, y
  `scenarios_fleet.rs` vigila que la marca que la concede no salga del árbol.
- **El panel de una configuración muestra el comando para iniciar sesión solo en
  las creadas en esa ejecución de la aplicación.** `fleet/list` nunca repite una
  ruta, y el gesto solo viaja en la respuesta de crear. Para las demás, el panel
  dice cómo inicia sesión el CLI; el botón es de `entrar-desde-la-flota`.
- **Renombrar y quitar se ofrecen también cuando el daemon no dice el origen** (un
  daemon anterior): rehúsa lo que no es suyo, con el archivo donde se cambia. Un
  origen que la interfaz no conoce se trata como ajeno.
- **Una configuración declarada por el proyecto dice «Escrita a mano»** en la celda
  de estado; su panel dice «Declarada por este proyecto» y nombra
  `.meltemi/config.toml`.
- **Una sesión sin configuración propia dice «predeterminada»** donde antes decía
  «sin perfil».
- **El consumo y la carrera reciben un identificador y nada más**: nombran la
  configuración a partir del catálogo, que piden al abrirse, y por el
  identificador cuando el catálogo no la trae.
- **El velo del diálogo cancela al pulsarlo**, como todos: una prueba viva lo exige
  («Ningún velo queda sin cierre»).
- **Un motivo que atañe al identificador** (`name_invalid`, `name_taken`) no tiene
  campo en el formulario: se muestra junto al botón, con el texto del daemon.
- **Las columnas del árbol son fijas** y el detalle técnico pone cada rótulo sobre
  su valor: con el panel abierto en una ventana de 900 px el árbol mide unos
  400 px y nada queda fuera de la vista.

**TUI, CLI y Android (grupo 3)**

- **La tecla de la Flota es `i`**, libre en todas las vistas. Con ningún agente
  instalado el grupo se muestra desplegado y la tecla no tiene nada que hacer.
- **El pie la anuncia con la palabra de su línea**: «i desplegar» o «i plegar»,
  antes de la salida. Al fusionar `avisos-que-se-van` el pie ganó «b avisos» y la
  cuenta de los que nadie ha mirado, y «i sin instalar» ya no cabía en 80
  columnas. Donde no caben los dos (80 columnas con avisos sin ver) el pie
  conserva enteras la cuenta y la salida, y la línea del grupo sigue nombrando
  la tecla. Donde la tecla no tiene nada que hacer, el pie no la anuncia.
- **El remedio de un agente va justo bajo su línea**, antes de sus
  configuraciones.
- **Las configuraciones se ordenan por nombre sin distinguir mayúsculas**; el
  escritorio usa el orden del idioma. Con letras con signo pueden diferir.
- **El campo de captura no trae lo ya escrito tras un rehúso**: el aviso lo repite
  entre comillas, que es lo que la spec pide («no descartar en silencio»).
- **`quitar <id>` se suma a `unlink`** en la paleta, y `renombrar` a `rename`.
- **`--id` y `--dry-run` van después de `link`**, como las demás opciones propias
  de un verbo. Con las dos a la vez el CLI pregunta primero sin identificador: un
  daemon anterior ignoraría `dryRun` y crearía la configuración.
- **`meltemi fleet` dice el estado en la primera columna** («ready», «adapter
  missing», «not installed») donde decía «detected»; la coletilla «(profile →
  agente)» desaparece, porque la configuración va bajo su agente.
- **Ni el CLI ni la TUI pueden dar la variable del proveedor** de un agente que no
  la declara. Ya era así; el rehúso lo dice y remite al escritorio y a
  `config.toml`. Propuesta futura: `link --context-var`.
- **La TUI también nombra la configuración de una sesión por su nombre**
  (`profileLabel`), y su filtro la encuentra por nombre o por identificador: la
  lista de sesiones ya mostraba el identificador entre corchetes, y dejarlo así
  habría hecho de `profileLabel` algo que solo el escritorio consume (§4). La
  salida humana de `meltemi sessions` no lista la configuración, ni antes ni
  ahora; bajo `--json` el campo viaja.

**Documentación (grupo 4)**

- **La sección de la guía se llama «Varias configuraciones de un agente»** (antes
  «Varias cuentas y suscripciones»), y el ejemplo de `config.toml` gana `label`.
  La prueba que la localizaba por su título sigue al título nuevo.
- **La guía de inicio decía «Flota → Configurar»**, un botón que D2 retira: dice
  ahora que en Flota se añaden configuraciones a un agente.
- **`docs/plan-de-cambios.md` no se tocó** (tarea 4.2): lo actualiza quien coordina
  las changes en curso.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Dos nombres iguales en agentes distintos dan `trabajo` y `trabajo-2` | El identificador se ve antes de crear y en el panel; `--id` lo fija |
| Queda un rótulo con la palabra vieja | La prueba de vocabulario sobre los dos catálogos |
| El grupo plegado esconde un agente recién instalado | Al instalarse deja el grupo y aparece arriba, desplegado |
| `configuracion-con-lo-suyo` toca el mismo almacén | Este cambio va primero y solo añade `label` |

## Entregas

1. Contrato y daemon (D4, D5, D8). 2. Escritorio: árbol, formulario y paneles (D1,
D2, D3, D6, D7). 3. TUI, CLI y Android (D9, D10). 4. Documentación y prueba con la
instalación real.
