# Design — reglas-de-un-repositorio-ajeno

Maqueta: `docs/ux/mockups/meltemi-completo.html`.

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Un `allow` del archivo del proyecto no rige hasta que lo aceptas en este equipo, y un `deny` rige siempre? | **Sí** (D1). Es el cambio entero |
| P2 | Al actualizar, ¿las reglas que ya hay en tus proyectos quedan sin aceptar? | **Sí**, una vez por proyecto (D4). No se puede distinguir la que creaste de la que llegó con un `git pull`, y darlas todas por buenas bendeciría el repositorio clonado ayer |
| P3 | ¿Se pueden revisar y aceptar las reglas de un proyecto desde el teléfono? | **No** (D7). El teléfono lo dice en la petición y decide esa petición. Aceptar reglas se hace en el equipo, con el archivo a mano |
| P4 | El encargo pide guardar la aceptación «en los datos del usuario». ¿Vale la carpeta de configuración? | **Sí** (D3). Sigue fuera del repositorio, y es la carpeta que el motor ya sabe proteger |

## D1 — Un `allow` del repositorio espera; un `deny` rige

Al cargar las reglas, el daemon separa las del archivo del proyecto en tres:

- **`deny`**: rigen siempre. Restringir no necesita permiso de nadie.
- **`allow` aceptado en este equipo**: rige, con el ámbito de proyecto y la
  precedencia de siempre.
- **`allow` sin aceptar**: no rige. Se guarda aparte para poder decir qué
  habría concedido (D6).

Las reglas globales, que viven en la carpeta del usuario, no cambian. Las de
sesión tampoco.

La separación ocurre en el único sitio donde se cargan
(`core/meltemid/src/permissions.rs:571-586`), así que vale para todo flujo que
abre una sesión: la libre, la del método, proponer y continuar.

Con esto desaparece también el caso más raro de hoy: un `allow` del repositorio
ya no gana a un `deny` global sin que la persona lo haya visto.

**Cómo lo resuelven otros, en una frase.** VS Code pide confianza una vez para la
carpeta entera y sin ella deja trabajar con menos, y `direnv allow` aprueba un
archivo por su contenido y vuelve a pedirlo cuando cambia: este diseño aprueba
por contenido, baja la unidad a cada regla y conserva que sin aceptar se trabaja.

**Alternativa descartada**: confiar en la carpeta entera. Sería un sí a todo lo
que el repositorio traiga después.

## D2 — Se acepta cada regla, por lo que dice

Una regla es sus cinco campos: efecto, herramienta, prefijo de comando, `exact` y
prefijo de ruta. Dos reglas son la misma cuando los cinco coinciden. Aceptar una
regla es guardar esos cinco campos.

- Una regla que cambia en cualquier campo es otra regla. Espera.
- Reordenar el archivo, o cambiar un comentario, no pide nada.
- Quitar una regla del archivo no pide nada. Su aceptación sobra y se limpia.
- Lo que se muestra al volver a pedir es la diferencia: las reglas nuevas, y las
  aceptadas que ya no están en el archivo.

**Alternativa descartada**: la huella del archivo entero. Vuelve a pedir por un
comentario, y no permite revisar una a una. La huella se usa en otro sitio (D5).

## D3 — La aceptación vive en la carpeta del usuario, y nadie la escribe por él

Un archivo por proyecto en `<config>/accepted-rules/<clave-del-proyecto>.toml`,
con la raíz del proyecto, las reglas aceptadas con su fecha y las que la persona
vio y dejó. La clave es la que el daemon ya deriva de la raíz canónica
(`core/meltemi-client/src/paths.rs:114-126`).

Es el mismo sitio y la misma forma que la aprobación de la preparación de
worktrees (`core/meltemid/src/worktree_setup.rs:99-107`).

**Ninguna regla ni modo concede escribir ahí.** La carpeta entra en la lista de
lo que «dice qué se concede», junto a los dos archivos que ya están
(`core/meltemid/src/tree.rs:50`). Un agente que pudiera escribirla se aceptaría
las reglas a sí mismo.

Consecuencias que se aceptan:

- Mover o renombrar la carpeta del proyecto vuelve a pedir. Dos copias del mismo
  repositorio se aceptan por separado.
- Un worktree de tarea usa la aceptación de su proyecto, que es de quien toma las
  reglas (`core/meltemid/src/server.rs:2877-2884`).
- No viaja entre equipos. Es lo que se quiere.

**Alternativa descartada**: la carpeta de datos. El árbol de la sesión conoce la
de configuración y ya la trata entera como lo que gobierna
(`tree.rs:214-234`); la de datos no la conoce.

**Alternativa descartada**: un archivo local dentro de `.meltemi/`, fuera de git.
Un agente lo alcanza con una edición del proyecto.

**Límite declarado.** Un comando aprobado puede escribir en cualquier sitio, y
puede invocar `meltemi projects accept`. Es el límite que ya tiene
`meltemi approve`: Meltemi no interpreta el shell, un comando sin regla pregunta
con su texto entero a la vista, y para uno que nombra a Meltemi no se ofrece
regla (`core/meltemid/src/offers.rs:190-200`).

## D4 — Lo que la persona crea queda aceptado

«Siempre… en este proyecto» escribe la regla en el archivo del repositorio
(`core/meltemid/src/server.rs:3412-3441`). En el mismo paso queda aceptada en
este equipo. Si la aceptación no se puede escribir, la regla rige en las sesiones
vivas como hoy y la respuesta lo dice: la siguiente sesión la pedirá.

Si la regla que la persona va a crear es igual a una que espera, no se escribe
dos veces: se acepta la que está.

**Al actualizar.** Las reglas que ya están en los archivos de proyecto aparecen
sin aceptar, una vez. Es una pantalla por proyecto y un gesto (P2).

## D5 — Se acepta lo que se vio, y rige desde ya

Dos verbos nuevos:

- `permission/project-rules`: qué trae el archivo del proyecto y en qué estado
  está cada regla (espera, aceptada, restricción), las aceptadas que ya no están,
  el archivo, y una **huella** del conjunto que espera.
- `permission/accept-rules`: acepta, deja o retira reglas. Lleva la huella que se
  mostró.

El daemon vuelve a leer el archivo al aceptar. Si la huella no coincide, rehúsa y
pide mirar otra vez. Es la misma guarda que la de la preparación de worktrees
(`worktree_setup.rs:124-128`): entre mirar y aceptar pudo llegar un `git pull`.

Una regla aceptada entra de inmediato en las sesiones vivas del proyecto y
resuelve lo que esperaba, como una regla creada al decidir
(`server.rs:3378-3403`). Entra la regla aceptada, no el archivo: una edición del
archivo a mitad de sesión sigue sin conceder nada.

Retirar una aceptación la saca de las sesiones vivas desde la siguiente petición.

**Rastro.** El archivo de aceptación guarda cada regla con su fecha. Cada sesión
viva alcanzada anota `permission_rules_accepted` o `permission_rules_withdrawn`,
con las reglas y el archivo.

## D6 — La petición dice lo que una regla sin aceptar habría concedido

Cuando una petición llega a la persona y una regla sin aceptar la habría
concedido, la entrada de la cola lleva esa regla. Las cuatro superficies lo dicen
con la misma frase. Sin esto, quien clona un proyecto de su propio equipo no
entiende por qué se le pregunta lo que a su compañero no.

`project/list` dice, por proyecto, cuántas reglas esperan y cuántas son nuevas
desde la última vez que la persona las vio. `permission/rules` añade las que
esperan a lo que ya dice de una sesión.

## D7 — Qué puede cada superficie

| | Ver | Aceptar, dejar, retirar | En la petición |
|---|---|---|---|
| Escritorio | Permisos, y el menú de autonomía | sí | la frase y «Revisar» |
| TUI | paleta `reglas del proyecto` | sí | la frase y la tecla |
| CLI | `projects rules` | `projects accept`, `projects withdraw` | `permissions` lo dice |
| Android | no | no | la frase |

El teléfono sigue pudiendo decidir la petición y crear la regla que el daemon
propone para ella, con sus dos pasos. Eso no acepta nada del repositorio: es una
regla que la persona ve entera antes de confirmar.

## Pantallas

**Aviso**, cuando un proyecto tiene reglas nuevas que esperan. Cómo se muestra es
de `avisos-que-se-van`; el texto y el destino son estos:

> **Scheduled trae 3 reglas que permiten sin preguntar.** No rigen hasta que las
> aceptes en este equipo. · Revisar

**Permisos › el proyecto.** Una sección por proyecto con reglas en su archivo:

> **Reglas que trae Scheduled** · `.meltemi/permissions.toml`
>
> **Esperan tu aceptación (3)**
> Permite ejecutar `npm test` y nada más
> Permite editar todo lo que esté en `src/`
> `!` Permite ejecutar **cualquier comando** — esta regla no nombra ninguno
>
> [ Aceptar las 3 ]  [ Revisar una a una ]  [ Dejar sin aceptar ]
>
> **Aceptadas en este equipo (2)** · cada una con «Retirar»
> **Restricciones (1)** · rigen siempre: Deniega ejecutar lo que empiece por `git push`
> **Ya no están en el archivo (1)** · se olvidan al aceptar o dejar
>
> Una regla aceptada de este proyecto pesa más que tus reglas para todos los
> proyectos. Sin aceptarlas puedes trabajar igual: solo se pregunta más.

- Cada regla se dice en palabras, con las mismas que usa el botón de permitir.
- Una regla sin comando ni ruta lleva `!`, el tono `--warn` y su frase. «Aceptar
  las N» pide una confirmación que la nombra cuando hay alguna.
- «Revisar una a una» pone en cada regla «Aceptar» y «Dejar».
- «Dejar sin aceptar» guarda que la persona las vio. El aviso no vuelve hasta que
  haya una regla nueva. Siguen en la lista y se pueden aceptar después.
- Si el archivo cambió: «Las reglas cambiaron mientras las mirabas. Míralas otra
  vez.», y la lista se vuelve a leer.

**Menú de autonomía del compositor**, en «Reglas que rigen aquí»:

> 3 reglas del proyecto esperan tu aceptación · Revisar

**En una petición** (compositor, bandeja y teléfono):

> Una regla de este proyecto lo permitiría. No rige porque no la has aceptado en
> este equipo. · Revisar las reglas

En el teléfono la frase termina en «Se acepta en el equipo.» y no hay acción.

**TUI.** La paleta ofrece `reglas del proyecto` (`project rules`). Lista con
símbolo y palabra, los del diagnóstico y con su gemelo ASCII: `○ espera`,
`✓ aceptada`, `✕ deniega`, y `!` en la regla amplia. `a` acepta las que esperan,
con confirmación; `Intro` acepta o deja la elegida; `r` retira. La bandeja dice la
frase de la petición y `g` lleva a la lista.

**CLI**, en inglés:

```
$ meltemi projects rules .
.meltemi/permissions.toml · 3 waiting · 2 accepted · 1 restriction
  1  waiting    allow tool execute, the command `npm test` and no other
  2  waiting    allow tool edit, everything in src/
  3  waiting !  allow tool execute — names no command: every command
  4  accepted   allow tool execute, commands starting with `cargo test` …
  5  accepted   allow tool edit, everything in docs/
  6  always     deny tool execute, commands starting with `git push`
accept what you have read: meltemi projects accept . 4f1c9a2e [1 2 …]
```

`projects accept <raíz> <huella> [<n>…]` acepta las numeradas, o todas las que
esperan. `projects withdraw <raíz> <n>…` retira. `rules <sesión>` añade una línea
con las que esperan. La huella va siempre, como en `lead setup … trust`.

De la barra lateral este cambio no necesita nada.

## Lo que la implementación precisó

- **La medición de 1.1 vive en `core/meltemid/tests/e2e_reglas_del_repositorio.rs`**, no en
  `tests/governance.rs`: ese archivo es el lint de los documentos de la comunidad y no abre
  daemons. Las dos pruebas de 1.1 son las primeras de ese archivo, vueltas del revés en 1.2.
- **La separación ocurre en `permissions::load_rules`**, que leen los cinco flujos que abren
  sesión: la libre (y `lead/start`), `propose`, `worktree/dispatch`, `sdd/implement` y la
  conversación que continúa. Lo que espera queda en `RuleSet::waiting`, que `evaluate` no lee.
  `sdd/implement` ya no cuenta un `allow` sin aceptar como «hay reglas»: sin otra regla, baja a
  supervisado.
- **El almacén es estricto.** No cuenta, y lo dice como diagnóstico, cuando no se puede leer,
  trae un campo que no conoce o le falta uno, se escribió para otra raíz, es un enlace o un punto
  de reanálisis, tiene otro nombre en el disco (Unix) o vive dentro del proyecto. Al escribir, uno
  cuyo contenido no se lee se empieza de nuevo; uno que es un enlace o que queda dentro del
  proyecto se rehúsa. Una raíz que no se resuelve no tiene nada aceptado.
- **La huella cubre lo que la lista mostró**, no solo el conjunto que espera: la raíz resuelta y
  cada regla con su número, su estado y sus cinco campos, y las que ya no están. Así un número de
  la CLI significa la misma regla al aceptar; un archivo reordenado entre mirar y aceptar se
  rehúsa. Son 16 cifras hexadecimales (64 bits), no 8: con 8, quien escribe el repositorio podría
  buscar un archivo distinto con la misma huella.
- **Las pruebas que daban por hecho un `allow` del proyecto** lo aceptan ahora en el equipo del
  daemon de la prueba (`accepted_rules::accept_all_listed`), que es mirar la lista y aceptar todas.
- **El sello del almacén** cubre la carpeta `accepted-rules` como la nombra la configuración y
  como se resuelve si es un enlace, lo que lleva allí desde un enlace del proyecto, y el texto de
  un comando o argumento que la nombra (`{config}/accepted-rules`, `meltemi/accepted-rules`,
  `meltemi/config/accepted-rules`). Un enlace duro hacia el almacén se detecta al leerlo solo en
  Unix: en Windows la biblioteca estándar no da el número de nombres de un archivo. Sigue el límite
  declarado: un comando aprobado escribe donde quiera.
- **El contrato** abre el dominio 7xxx con `7000 project_rules_changed`. `permission/decide` gana
  `ruleAccepted` (D4), la entrada de la cola `waitingRule` (D6), `permission/rules` la lista
  `waiting`, aparte de `rules`, y `project/list` `rulesWaiting` y `rulesNew`.
- **CLI.** `projects accept` compara primero la huella que se le da con la de una lectura nueva y,
  si no coinciden, no acepta nada (código `12`); solo entonces traduce los números. `projects
  withdraw` no lleva huella en la gramática: usa la de la lectura que acaba de hacer, y retirar
  solo restringe. `projects` dice cuántas reglas esperan en cada proyecto.
- **TUI.** En la lista, Intro acepta la elegida, `d` la deja y `r` retira una aceptada; `a` pide
  confirmación para aceptar todas. El diseño juntaba aceptar y dejar en Intro.
- **Escritorio.** Hay sección para cada proyecto con reglas que esperan y para el proyecto
  activo, que muestra también lo aceptado y las restricciones: `project/list` no dice cuántas
  reglas tiene un archivo en total. El aviso es de la clase «espera», su acción dice «Revisar» y
  se da también al abrir si un proyecto trae reglas que nadie vio. `Mobile.svelte` no cambió: el
  teléfono usa el mismo componente de la petición con sus controles táctiles, que dice la frase y
  no dibuja la acción.

## Lo que no se verificó

- Que una regla `allow` con `execute` y sin prefijo permita todo comando. Se leyó
  en `permissions.rs:428-500`; la tarea 1.1 lo ejecuta contra un repositorio de
  prueba antes de nada.
- Cuántos proyectos del mantenedor tienen hoy reglas en su archivo, y cuántas
  pantallas verá al actualizar.
- Que la clave del proyecto sea estable ante una ruta escrita con otras
  mayúsculas o por un enlace. Se deriva de la ruta canónica; no se probó en
  Windows con una unidad sustituida.
- Las descripciones de VS Code y de `direnv` salen de su comportamiento conocido,
  no de una prueba hecha hoy.
- Qué más de `.meltemi/config.toml` relaja algo. Solo se leyó `project-reads`,
  que restringe.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| «Aceptar las N» se pulsa sin leer | Cada regla en palabras; la amplia va marcada y pide confirmación que la nombra; se puede retirar |
| El archivo cambia entre mirar y aceptar | La huella: el daemon rehúsa y pide mirar otra vez |
| Un agente escribe la aceptación | Ninguna regla ni modo lo concede; pregunta siempre, con su advertencia |
| Un agente edita el archivo de reglas con permiso | Su `allow` nuevo espera aceptación: dos cerrojos |
| Quien actualiza se encuentra preguntas que no tenía | Una pantalla por proyecto, un gesto; la petición explica por qué pregunta; se dice en las notas |
| La persona acepta y olvida que pisa su `deny` global | La frase fija de la pantalla; cambiar la precedencia queda nombrado |

## Entregas

1. El motor, los dos verbos y la CLI (D1 a D5). Con esto el hueco está cerrado
   y ya se puede aceptar desde una terminal. Es más estricto que lo publicado en
   todos los casos, así que puede salir antes de la revisión.
2. Escritorio, TUI y Android, y la frase en la petición (D6, D7).
3. Revisión independiente, documentación y prueba con un repositorio real.
