# Design — maquina-que-no-llega

## Context

### Qué trabajos piden macOS y quién los necesita

Leído en los tres flujos de `main` (`6ddc161`) el 2026-12-23. Todos piden
`macos-latest` y ninguna otra etiqueta de macOS.

| Flujo | Trabajo | Qué produce | ¿Decide la publicación? |
|---|---|---|---|
| `ci.yml` | `test (macos-latest)` | formato, clippy, build y suite | Sí: Release solo arranca si CI termina en `success` |
| `build.yml` | `unsigned build (macos-latest)` | `meltemi-macOS.tar.gz` y el DMG, sin firma, siete días | No: Release no lo mira |
| `release.yml` | `release gates (macos-latest)` | los gates sobre la versión estampada | Sí, con `fail-fast` |
| `release.yml` | `package & checksums (macos-latest)` | `meltemi-macOS.tar.gz` | Sí: es un asset requerido |
| `release.yml` | `GUI installers (macos-latest)` | `meltemi-desktop-macOS.dmg` | Sí: es un asset requerido |

Release reserva el tag en `version`, antes de los gates. Si después falta una
máquina, el tag queda reservado y un relanzamiento termina la misma versión
(`release-automatica-main` D4).

### De dónde salen los quince minutos

De GitHub. Ningún flujo declara `timeout-minutes` ni otro límite sobre la cola.
La página de límites de GitHub da 24 horas de cola para runners propios y no da
ninguna cifra para los suyos.

### Qué se publica hoy para macOS

- Los flujos compilan sin `--target`, para la arquitectura de la máquina. El
  log del trabajo de macOS del 2026-12-22 dice `Default host:
  aarch64-apple-darwin` e imagen `macos-26-arm64`.
- Se publican un archivo del núcleo y un DMG, sin arquitectura en el nombre y
  sin firma de plataforma (`docs/release.md`, «Platform signing»).
- La documentación promete «macOS 13+» y no nombra la arquitectura.

### Cómo describe la API un trabajo que ninguna máquina tomó

Leído de la API el 2026-12-23, del cuarto intento de `test (macos-latest)`:

```json
{
  "status": "completed", "conclusion": "cancelled",
  "runner_id": 0, "runner_name": "", "steps": [],
  "created_at": "2026-12-23T23:21:50Z", "started_at": "2026-12-23T23:21:50Z",
  "completed_at": "2026-12-23T23:36:51Z", "labels": ["macos-latest"]
}
```

Sus anotaciones traen una de nivel `failure`, «The job was not acquired by
Runner of type hosted even after multiple attempts», y una de nivel `notice`
sobre la capacidad de las máquinas macOS arm64. La ejecución quedó con
`conclusion: failure`, `event: push`, `head_branch: main`, `run_attempt: 4`.
Cada intento que terminó, también los relanzados a mano, hizo arrancar una
ejecución de Release, que se omitió por no ser `success`.

### Qué dice la documentación de GitHub (leída el 2026-12-23)

- Etiquetas estándar de macOS para repositorios públicos: en arm64,
  `macos-latest`, `macos-15` y `macos-26` (3 núcleos, 7 GB); en Intel,
  `macos-15-intel` y `macos-26-intel` (4 núcleos, 14 GB). `macos-latest` apunta
  a la imagen de macOS 26 arm64.
- «During periods of high demand, jobs that run on macOS runners may take
  longer to start.» No dice si las etiquetas arm64 comparten máquinas.
- Cinco trabajos de macOS a la vez en el plan gratuito. Un push de este
  repositorio pide dos a la vez, y tres si Build y Release se solapan.
- Una ejecución se puede relanzar hasta 30 días después y 50 veces como máximo,
  contando los relanzamientos parciales.
- `workflow_run` usa el archivo del flujo de la rama por defecto y no encadena
  más de tres niveles.
- Los eventos que provoca el token del flujo no crean ejecuciones nuevas, salvo
  `workflow_dispatch` y `repository_dispatch`. No dice si `workflow_run` se
  emite cuando una ejecución relanzada con ese token termina.
- Los runners grandes de macOS exigen una tarjeta registrada.

### Lo que no se sabe

1. Si otra etiqueta arm64 usa máquinas distintas, y si las de Intel tienen más
   capacidad. No se probó ninguna.
2. Si al terminar un relanzamiento hecho con el token del flujo GitHub emite
   `workflow_run`. De eso depende que Release arranque sola después (D8).
3. Qué conclusión recibe una ejecución de Release cuando `gates` de macOS no
   tiene máquina y `fail-fast` cancela a sus hermanos. No ha ocurrido.
4. Si los relanzamientos automáticos generan correos al mantenedor.

## Opciones comparadas

| | Qué cuesta | Qué cambia para quien instala en macOS | Qué deja sin resolver | Promesa o regla que rompe |
|---|---|---|---|---|
| **A. No cambiar nada** | Nada | Nada | Todo: la release espera a que alguien relance, a la hora correcta | Ninguna; pero el paso ya falló en tres fechas |
| **B. Relanzar solo lo que no arrancó** | Un flujo, un script y sus pruebas | Recibe lo mismo, a veces horas después | Un día sin máquinas más largo que el cupo | Pide enmendar un control: una elevación que no publica |
| **C. Etiqueta Intel** | Tres flujos, rutas de artefactos y las pruebas que los fijan | Ver abajo | No se sabe si Intel tiene más capacidad | Ver abajo |
| **D. Fijar otra etiqueta arm64** | Una palabra en tres flujos y en dos pruebas | Nada | Lo mismo que hoy, si las máquinas son las mismas | Ninguna |
| **E. Publicar sin macOS y completar después** | Rehacer la publicación | El enlace de la última versión deja de traer macOS | — | Cuatro requisitos y §7 |
| **F. Runners grandes de macOS, de pago** | Dinero y una tarjeta en la cuenta | Nada | No se sabe si tienen otra capacidad | Ninguna; cambia el plan, que solo decide el mantenedor |
| **G. Un Mac propio como runner** | Una máquina encendida y mantenida | Nada | — | Ejecutaría código de pull requests en una máquina del mantenedor |

**C, en detalle.** Tiene dos formas. Compilar y publicar para Intel cambia lo
que se descarga: los Mac con Apple silicon lo correrían traducido, o no lo
correrían. Compilar para arm64 desde una máquina Intel conserva lo publicado,
pero la suite correría el binario de Intel y nunca el que se publica, lo que
debilita «construir y probar en macOS». Además, una etiqueta no se puede usar
solo como respaldo: `runs-on` no cambia cuando la cola se agota, así que el
cambio sería permanente.

**D, en detalle.** `macos-latest` ya es `macos-26`, así que fijar esa no cambia
nada para la capacidad. `macos-15` es otra imagen; el aviso de GitHub habla de
«macOS arm64 runners» en conjunto y nada indica que tenga máquinas aparte. Fijar
la imagen tiene otro mérito, la reproducibilidad, y se anota como propuesta
futura.

**E, en detalle.** Rompe «Publicación idempotente y compatible con releases
inmutables» (nada se adjunta tras publicar), «Nombres de artefacto estables»
(el enlace de la última release dejaría de resolver el DMG), «Instaladores de
la GUI de escritorio» (cada plataforma recibe el suyo), «Pipeline de release
con gates duros» y §7 (las tres plataformas antes de publicar), y la lista de
assets requeridos de `automatic-release.mjs`.

## Decisions

### D1 — Relanzar, no rodear

Se elige B. Las tres fechas tienen la misma forma: el código estaba bien y
faltó una máquina. Lo proporcional es repetir la petición, que es lo que ya se
hace a mano, y no cambiar lo que se construye ni lo que se promete para esquivar
una falta de capacidad de un tercero. C se vuelve a proponer con datos si el
cupo de D4 se agota tres veces en noventa días: las ejecuciones del flujo nuevo
son ese registro.

### D2 — Qué es «ninguna máquina lo tomó»

Un trabajo cuenta solo si se cumplen las tres cosas:

1. terminó `cancelled` y no ejecutó ningún paso;
2. no tiene máquina asignada (`runner_id` 0 o nulo, `runner_name` vacío);
3. una anotación suya de nivel `failure` contiene «not acquired by Runner».

La tercera depende de un texto de GitHub. Es deliberado: un trabajo que una
persona cancela mientras espera tiene la misma forma en las dos primeras, y solo
la anotación los distingue. Si GitHub cambia el texto, el flujo deja de
relanzar y todo queda como hoy; nunca relanza de más.

### D3 — Qué ejecuciones se miran

La ejecución se relanza solo si todo esto es cierto, leído de la API y no del
evento:

- es de este repositorio, no de un fork, y de `ci.yml`, `build.yml` o
  `release.yml`;
- su rama es `main`;
- terminó con `conclusion: failure` (una cancelada por una persona, o por un
  push más nuevo en Build, termina `cancelled` y no se toca);
- al menos un trabajo de su último intento cumple D2;
- ningún trabajo terminó `failure` ni `timed_out`. Un hermano cancelado por
  `fail-fast` no cuenta como fallo propio.

No se exige que el commit siga siendo la punta de `main`: cada push publica su
propia versión, y abandonar el relanzamiento de un commit anterior es lo que
dejó sin existir la v0.2.41.

### D4 — Cuánto y cuándo

Una lista de esperas, en minutos, escrita en el flujo y en ningún otro lugar:

```
0 0 0 45 45 45 45 45 45 45
```

El intento que acaba de fallar indexa la lista. Tras el intento 1, 2 o 3 se
relanza enseguida; tras los intentos 4 a 10 se espera 45 minutos; tras el 11 no
se relanza. Como cada intento pasa quince minutos en cola, los cuatro primeros
cubren la primera hora y los siete siguientes van a uno por hora: unas ocho
horas. Queda lejos del máximo de 50 de GitHub.

El cupo se cuenta con `run_attempt`, así que los relanzamientos a mano gastan
del mismo. Después de esperar, el script vuelve a leer la ejecución: si ya no
está terminada o su intento cambió, alguien la relanzó y no se hace nada.

Las esperas ocurren en el propio job, en un runner de Linux, con
`timeout-minutes: 60`. Un temporizador de entorno esperaría sin ocupar una
máquina, pero es configuración del repositorio y esa vive en otro lado; no
compensa para un caso que ocurre pocas veces al año.

### D5 — La forma del flujo

Boceto, no archivo: el flujo se escribe en la implementación.

```yaml
name: Retry
on:
  workflow_run:
    workflows: [CI, Build, Release]
    types: [completed]
    branches: [main]
  workflow_dispatch:
    inputs:
      run_id: { description: Run to examine. A dispatch reports and never re-runs, required: true, type: string }
permissions:
  contents: read
concurrency:
  group: retry-${{ github.event.workflow_run.id || inputs.run_id }}
jobs:
  rerun:
    name: re-run what no runner took
    if: github.event_name == 'workflow_dispatch' || github.event.workflow_run.conclusion == 'failure'
    runs-on: ubuntu-latest
    timeout-minutes: 60
    permissions:
      contents: read
      actions: write   # re-run; the one write permission of this workflow
      checks: read     # the job's annotations
    steps:
      - uses: actions/checkout@<commit> # v4.4.0
        with: { ref: "${{ github.workflow_sha }}", persist-credentials: false }
      - env:
          GH_TOKEN: ${{ github.token }}
          RUN_ID: ${{ inputs.run_id || github.event.workflow_run.id }}
          REPORT_ONLY: ${{ github.event_name == 'workflow_dispatch' }}
          RETRY_WAITS_MINUTES: "0 0 0 45 45 45 45 45 45 45"
        run: node scripts/rerun-unacquired.mjs
```

- Usa el código de la rama por defecto (`github.workflow_sha`), como
  `authorize` en Release: nunca el del commit que disparó.
- El número de ejecución entra por una variable de entorno, no interpolado en
  un comando.
- No nombra ningún secreto y no corre en ningún entorno. Los entornos `release`
  y `signing` siguen siendo solo de quien publica y de quien firma.
- La cadena más larga es CI → Release → Retry: dos niveles, dentro del límite.
- Coste en un día normal: una ejecución de `Retry` omitida por cada flujo que
  termina en `main`, tres por push. Release ya deja una así.

### D6 — Lo que el flujo dice

Escribe en el resumen de su ejecución, siempre:

- qué ejecución miró, de qué flujo y qué intento;
- qué decidió y por qué: relanzar, o no relanzar con la razón (hubo un fallo
  real, no es de `main`, alguien ya la relanzó, se agotó el cupo);
- los trabajos sin máquina, por su nombre, con el texto de la anotación.

Cuando el cupo se agota, además falla, con un mensaje que nombra la ejecución y
dice que la publicación de ese commit espera a un relanzamiento a mano. Ese
fallo es el aviso: se ve en la lista de Actions y en la marca del commit. No se
abre ningún issue ni se llama a ningún servicio: pediría otro permiso de
escritura para decir lo mismo.

### D7 — La regla en un script con pruebas

`scripts/rerun-unacquired.mjs`, Node sin paquetes, con dos funciones puras:
`unacquired(job, annotations)` (D2) y `decide(run, jobs, annotations, policy)`
(D3 y D4), que devuelve la acción y su razón. Lo que habla con la API queda
aparte y fino. Las pruebas usan como fixtures las respuestas reales del
2026-12-23 y una por cada rama de la decisión, y corren en CI junto a las de
`automatic-release.mjs`.

### D8 — Cómo sigue la release

Cuando el relanzamiento de CI termina en verde, Release arranca por el mismo
`workflow_run` de siempre y valida esa ejecución por la API: no mira quién la
relanzó. El flujo nuevo no lanza Release ni ningún otro flujo.

Esto supone que GitHub emite `workflow_run` al terminar un relanzamiento hecho
con el token del flujo, y eso es lo que no se sabe (punto 2). No se puede
comprobar antes del merge, porque un flujo de `workflow_run` solo corre desde
la rama por defecto. La primera vez que ocurra de verdad se observa y se anota.
Si resulta que no se emite, la release de ese commit se recupera como hoy,
lanzando Release a mano con el número del CI, y se propone el ajuste en una
change aparte. No se construye ahora una salida para un problema que quizá no
existe.

### D9 — La enmienda del control de permisos

«Controles estructurales del camino sin paso humano» dice que solo los jobs que
publican elevan permisos. El job nuevo eleva uno y no publica. El requisito
pasa a admitir exactamente esa excepción: un job que relanza trabajos que
ninguna máquina tomó puede tener el permiso de escribir ejecuciones, ningún
otro de escritura, ningún secreto y ningún entorno. Un test lo fija por
nombre, como ya se fija el job que firma el APK.

Con ese permiso el token podría también cancelar o borrar ejecuciones. El
script no lo hace y el test fija que solo llama al relanzamiento de trabajos
fallidos.

### D10 — Ensayo sin efecto

Lanzado a mano con el número de una ejecución, el flujo lee, decide y escribe
el resumen, y no relanza aunque la decisión sea relanzar. Sirve para comprobar
en `main`, con la ejecución real del 2026-12-23, que el token puede leer lo que
necesita y que la regla la reconoce. Quien quiera relanzar a mano usa el botón
de GitHub, que ya existe.

## Risks / Trade-offs

- **Relanzar lo que no debía.** D2 exige tres pruebas y D3 cinco condiciones;
  cualquier duda termina en no hacer nada.
- **Tapar un problema real.** No puede: un trabajo que ejecutó un paso nunca se
  relanza, así que un test intermitente sigue fallando a la vista.
- **Ruido.** Hasta diez intentos más y diez ejecuciones de Release omitidas en
  un día malo. Es el precio de no esperar a una persona.
- **Un runner ocupado esperando.** Hasta cinco horas y cuarto en el peor día.
- **Depende de un texto de GitHub.** Si cambia, se vuelve al día de hoy.
- **No resuelve un día sin máquinas más largo que el cupo.** Lo dice al
  agotarse.

## Relación con otras changes

- `firma-de-plataforma` agrega `sign-macos` en `macos-latest`: una quinta
  máquina de macOS en el camino de la publicación. Esta change lo cubre sin
  cambios, porque mira trabajos, no nombres.
- `release-automatica-main` D4 ya garantiza que relanzar Release termina la
  misma versión. Esta change se apoya en eso y no lo toca.
