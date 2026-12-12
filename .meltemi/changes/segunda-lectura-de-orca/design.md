# Design — segunda-lectura-de-orca

## Context

Estado del 2026-12-11, leído en el árbol (`main` @ a52acc5, v0.2.42):

| Hecho | Valor |
| --- | --- |
| Changes abiertas en `.meltemi/changes/` | 39 (23 de ellas del orden de septiembre) |
| Changes archivadas | 108 |
| Capabilities vivas | 38 |
| Requisitos de `gui-shell` | 91 |
| Destinos del compañero móvil | 4, fijados por `mobile-nav.ts` y por la spec |
| Superficie de escritorio | Svelte 5 + Tauri 2 + CodeMirror 6, `desktop/ui/` |
| Superficie móvil | Tauri 2 móvil; reutiliza `desktop/ui/` |
| Design system normativo | `design-system/`; su forma para el código, `docs/ux/design-system.md` |

Cuatro hechos condicionan el diseño:

1. **El frontend es uno.** El compañero reutiliza `desktop/ui`, así que una
   regla de diseño escrita una vez sirve a las dos superficies, y una change
   de escritorio puede romper el teléfono sin que nadie lo mire.
2. **El cumplimiento del design system se comprueba a mano** (smoke visual por
   CDP sobre el binario release). Hay guardias puntuales en
   `desktop/tests/scenarios_shell.rs`, pero ninguna recorre la tabla de
   tokens ni las medidas.
3. **Veintitrés changes ya abiertas cubren parte de lo que Orca hace.** Si
   este plan les añadiera alcance, rompería la regla «nada se cuela» y dejaría
   propuestas validadas que ya no dicen lo que se va a hacer.
4. **El daemon no tiene red y no la va a tener** (§3), y toda capacidad suya
   se consume desde TUI y GUI por igual (§4). Varias brechas (mantener
   despierto, «visto», resumen del turno, delegación) son del daemon.

## Goals / Non-Goals

**Goals**: que cada brecha nueva tenga una change con nombre, propuesta y
sitio en el orden; que toda change de superficie de este plan cumpla una
lista de diseño comprobable; que lo que no se copia quede escrito con su
razón; que el orden diga qué va antes de qué y por qué.

**Non-Goals**: implementar; reescribir las changes abiertas; enmendar
constitución o rumbo; igualar a Orca feature por feature.

## Decisions

### D1 — El plan vive en `.meltemi/changes/`, con los cuatro artefactos del método

El propietario pidió el plan «con openspec». El formato es el mismo —proposal,
design, specs en deltas, tasks—, pero desde `migracion-openspec-a-meltemi` la
verdad viva y las changes están en `.meltemi/`, y `openspec/` se conserva como
histórico. Escribir aquí es lo que el motor valida y lo que `AGENTS.md` manda.

*Alternativa descartada*: `openspec/changes/`. Dejaría un plan que el motor de
este repositorio no lee.

### D2 — Ninguna change abierta cambia de alcance

Lo que Orca hace hoy en el terreno de una change ya abierta se anota en la
sección 5 del informe, como dato para su design cuando le toque. Lo que no
cabía en ninguna es una change nueva.

*Por qué*: una propuesta validada que ya no describe lo que se hará es peor
que no tenerla. Y la convención del proyecto es explícita: lo que surge se
anota como propuesta futura.

### D3 — Consolidación: dieciocho brechas, catorce changes

Se funden las que comparten archivos y capability, como se hizo en septiembre:

| Change | Brechas del informe que absorbe |
| --- | --- |
| `turno-que-se-resume` | CV-1 (pliegue del turno, archivos cambiados, plan) y CV-2 (recibo de la sesión): las dos leen el mismo registro y pintan el mismo sitio |
| `compositor-con-memoria` | CP-1 (borradores, historial, cola editable, entrega), CP-2 (instrucciones guardadas) y CP-3 (Enter con IME): todo es el compositor |
| `companero-que-avisa-bien` | MB-1 (denegar con instrucción, enlace profundo, disposición ancha, háptica) y MB-2 (confirmación biométrica) |
| `recetas-del-sistema` | OP-1: agenda con el planificador del sistema y daemon al iniciar sesión con el gestor de servicios del sistema |

Quedan nombradas sin abrir, fuera del orden: `atajos-a-medida`,
`mcp-a-la-vista`, `primeros-pasos`, `adoptar-sesiones-de-fuera`,
`icono-en-la-bandeja`.

### D4 — La regla de diseño es un requisito, y su guardia va segunda en el orden

La lista de entrega sale de aplicar `ui-ux-pro-max` al design system de
Meltemi. Lo que ya se cumplía no se repite; lo que era un hueco entra:

| Ámbito | Regla | Cómo se comprueba |
| --- | --- | --- |
| Color | Texto normal ≥ 4,5:1; texto grande, glifos y bordes de control ≥ 3:1; medido **por separado** en claro y en oscuro | cálculo sobre la tabla de tokens |
| Estado | Nunca solo color: glifo y palabra (regla vigente) | guardia existente |
| Foco | Anillo visible en todo control; orden de tabulación = orden visual; nada flotante tapa el control enfocado; un diálogo atrapa el foco, cierra con Esc y lo devuelve | recorrido de teclado automatizado por vista |
| Puntero | Objetivo ≥ 24 × 24 px CSS en escritorio | medición de cajas en el smoke |
| Táctil | ≥ 44 pt (iOS) / ≥ 48 dp (Android), ≥ 8 de separación; nada bajo la barra de gestos | medición a 375 px en el emulador |
| Arrastre | Toda acción por arrastre tiene camino de teclado y de un solo clic | escenario por acción |
| Entrada | Enter durante la composición IME no envía; un envío fallido conserva lo escrito | escenario del compositor |
| Avisos | La confirmación se va sola en 3–5 s y no roba el foco; el error se queda hasta resolverse; un contador vivo se anuncia como frase | escenario de avisos |
| Peligro | La acción destructiva pide confirmación, lleva color de peligro, está separada de la primaria y en el teléfono no descansa bajo el pulgar | escenario y medición de posición |
| Movimiento | Solo opacidad y transform; duraciones por token; la salida más corta que la entrada; interrumpible; `prefers-reduced-motion` honrado; nada se mueve bajo el cursor mientras se decide un permiso (regla vigente) | guardias existentes + lint de literales de duración |
| Texto | Truncar con elipsis y texto completo alcanzable; cifras tabulares; rutas e ids largos se parten sin romper la fila | fixtures de texto largo |
| Listas | Más de 50 elementos, virtualizadas | prueba con 500 elementos |
| Móvil | 375 px y apaisado; tamaño de texto del sistema al máximo sin recortes; volver conserva desplazamiento y estado; toda pantalla clave con enlace profundo | emulador |
| Idioma | Ningún texto incrustado; la expansión no recorta (regla vigente) | lint de i18n existente |

Tres recomendaciones de la habilidad se **rechazan**: fuentes de Google Fonts
(nada remoto, nada embarcado), acento verde (el acento es el azul de la
marca) y tema oscuro por defecto (se sigue al sistema).

El requisito vive en este paraguas (`gui-shell` y `mobile-companion`) porque
obliga a todas las hijas; `guardia-de-diseno` lo implementa y por eso va
segunda. Hasta que aterrice, cada change de superficie cita la lista en su
design y la comprueba a mano en su smoke.

*Alternativa descartada*: repetir la lista en cada propuesta. Catorce copias
que divergen.

### D5 — Delegación: herramientas MCP por stdio, y cada trabajador es una sesión gobernada

Forma, a grandes rasgos (el detalle es de `delegacion-gobernada`):

- El daemon ofrece a una sesión un servidor MCP por **stdio**, a través de un
  ayudante del propio CLI que habla con el socket local. No hay puerto (§3) y
  el protocolo es el estándar (§6). Exige `mcp-stdio-passthrough`, que ya
  está propuesta.
- Tres herramientas: delegar una tarea, reportar el resultado, preguntar a la
  persona. Sin más superficie.
- Un trabajador es una sesión como cualquier otra: su calle, su punto de
  restauración, su registro, el mismo proxy. **Solo una persona aprueba sus
  permisos**; un coordinador no puede aprobar por nadie.
- Cotas declaradas: profundidad, trabajadores simultáneos, intentos por tarea.
- Una tarea delegada puede nombrar una tarea de un `tasks.md`: la disciplina
  spec-first queda a un gesto, como el rumbo pide, sin ser peaje.

*Por qué no copiar la de Orca*: su estado vive en una base propia y su
permiso por defecto es acceso total; en Meltemi la delegación hereda el piso
de gobierno o no existe.

### D6 — Agenda y servicio: lo del sistema, con receta probada

`cron`, el Programador de tareas, `systemd --user` y `launchd` ya existen y
el usuario ya los gobierna. La receta se prueba con el agente simulado y dice
la frontera con palabras: sin cliente conectado, deciden las reglas guardadas
y todo lo demás se deniega y queda a la espera de revisión. Si la receta
muestra que al CLI le falta decir eso mismo en su salida, la change lo añade;
si no, es solo documentación y un smoke.

*Alternativa descartada por el propietario*: un planificador en el daemon.

### D7 — El compañero: cuatro verbos, y lo que no entra

Entra, dentro de monitorear, aprobar, revisar y dirigir: denegar con
instrucción, cola de direcciones sin conexión, enlace del aviso a la sesión,
disposición ancha, háptica de confirmación, confirmación biométrica opcional.

No entra: empezar una sesión nueva, adjuntar fotos, terminal, explorador de
archivos, edición. Ampliar exige enmienda fundacional (`mobile-nav.ts` lo
ejecuta como prueba).

### D8 — El orden

> **Enmendado el 2026-12-11** por `la-familia-como-plataforma` (design D10):
> la tanda de la familia —Forge y Diagrams— entra **segunda**, después de la
> tanda de piso. Las tandas 2 a 5 de abajo pasan a ser 3 a 6 sin cambiar por
> dentro, salvo `diff-que-se-deja-leer`, que se adelanta a esa tanda.

Criterios, en orden: (1) lo que REA encontró en la release propia se arregla
antes que cualquier feature; (2) la guardia de diseño antes que cualquier
change de superficie de este plan; (3) lo que el daemon debe saber antes que
lo que la interfaz pinta; (4) el escritorio antes que el teléfono, porque el
frontend es uno; (5) la apuesta grande al final, cuando su prerrequisito
exista.

| Tanda | Orden | Change | Vía | Nueva | Depende de |
| --- | --- | --- | --- | --- | --- |
| 1 · piso | 1º | `release-endurecida` | rápida | sí | — |
| | 2º | `guardia-de-diseno` | completa | sí | — |
| | 3º | `equipo-despierto` | completa | sí | — |
| | 4º | `recetas-del-sistema` | rápida | sí | — |
| | en curso | `abrir-con-lo-tuyo` | completa | no | ratificación |
| 2 · conversación | 5º | `herramientas-a-la-vista` | completa | no | — |
| | 6º | `turno-que-se-resume` | completa | sí | 5º |
| | 7º | `comandos-del-agente` | rápida | no | — |
| | 8º | `compositor-con-memoria` | completa | sí | 7º (comparte el menú `/`) |
| | 9º | `arrastrar-referencias` | rápida | no | — |
| | 10º | `orientarse-en-el-transcript` | rápida | sí | 5º |
| | 11º | `escritorio-que-recuerda` | rápida | no | — |
| | 12º | `visto-y-pendiente` | completa | sí | 11º (bandeja de avisos) |
| | 13º | `palancas-en-el-compositor` · `extension-acp-usage` | completas | no | — |
| 3 · revisar | 14º | `diff-que-se-deja-leer` | rápida | sí | — |
| | 15º | `anotar-el-diff` | completa | no | 5º, 14º |
| | 16º | `calle-lista-para-trabajar` | completa | sí | — |
| | 17º | `volver-a-este-turno` | completa | no | 5º |
| | 18º | `bifurcar-y-traspasar` | completa | sí | 17º |
| | 19º | `buscar-y-leer` · `panel-dividido` | completas | no | 11º |
| 4 · remoto y móvil | 20º | `lectura-por-el-daemon` | completa | no | — |
| | 21º | `conexion-en-calma` | completa | sí | — |
| | 22º | `apk-en-la-release` · `firma-de-plataforma` | completas | no | certificados |
| | 23º | `companero-que-avisa-bien` | completa | sí | 12º, 21º, 22º |
| 5 · apuesta | 24º | `mcp-stdio-passthrough` | rápida | no | — |
| | 25º | `delegacion-gobernada` | completa | sí | 24º, 16º |

Paralelizable: 1º, 3º y 4º no tocan `desktop/ui`; 14º y 16º son
independientes de la tanda 2; 21º puede empezar cuando 12º esté diseñada.
`flota-ampliada`, `codex-reanudar-y-mcp`, `motor-propio-byok`,
`distribucion-y-actualizacion`, `adjuntos-en-el-compositor`,
`segunda-ventana`, `demo-guiada` y las demás abiertas conservan su sitio en el
orden de septiembre.

### D9 — Paridad (§4): qué gana el daemon y quién lo consume

| Change | Lo que gana el daemon | GUI | TUI | CLI |
| --- | --- | --- | --- | --- |
| `equipo-despierto` | mantiene despierto el equipo mientras hay un turno en curso | segmento de la barra de estado y Ajustes | cabecera y ajuste | `meltemi status`, `doctor` |
| `visto-y-pendiente` | recuerda qué sesión terminada vio alguien, y cuándo llegó la última señal | bandeja, marcas, silencio | lo mismo | `meltemi sessions --unseen`, `seen` |
| `turno-que-se-resume` | compone el resumen del turno y el recibo desde el registro | pliegue y recibo | líneas de resumen | `meltemi log --summary` |
| `calle-lista-para-trabajar` | prepara la calle con lo que el proyecto declara, tras confianza explícita | diálogo de confianza, progreso | lo mismo | `meltemi worktree setup` |
| `bifurcar-y-traspasar` | abre una sesión desde un turno de otra, o con otro agente y un informe de traspaso | acción en el turno | tecla | `meltemi fork`, `handoff` |
| `delegacion-gobernada` | sirve las herramientas de delegación y el buzón | árbol de trabajadores en la sesión | lo mismo | `meltemi delegation` |

Las demás changes son de cliente y no añaden nada al daemon.

### D10 — Dependencias (§10)

Este paraguas no añade ninguna. Cada hija justifica las suyas en su design.
Ya se ve una: `release-endurecida` usa `cargo-auditable` como herramienta de
CI (no es dependencia del workspace). El resto se espera sin crates nuevos:
mantener despierto por los comandos del sistema y, en Windows, por la API que
los enlaces ya presentes exponen; la biometría por el plugin Kotlin que ya
sella la clave.

### D11 — La evidencia de REA no se versiona

Los identificadores y las sumas van en el informe; el paquete de evidencia
(117 MB) y los artefactos descargados quedan fuera del repositorio. Lo que sí
se versiona de la auditoría propia es su guarda (`release-endurecida`).

## Risks / Trade-offs

- **[Plan largo]** Catorce changes nuevas sobre veintitrés abiertas. →
  Solo propuestas; design just-in-time; el orden admite desviaciones anotadas.
- **[Perseguir a Orca]** Orca publica a diario y este plan podría convertirse
  en una lista de la compra. → Los criterios de D8 ponen primero lo propio
  (release, diseño), y el informe abre con dónde Meltemi va por delante.
- **[La guardia de diseño frena]** Una puerta automática nueva puede poner en
  rojo vistas que hoy se dan por buenas. → Nace midiendo y reportando; pasa a
  bloquear por regla, cuando esa regla está en verde.
- **[Confianza en el repositorio]** `calle-lista-para-trabajar` ejecuta un
  comando declarado por el proyecto. → Solo tras confianza explícita, por
  proyecto y por contenido del comando; nunca por abrir un repositorio.
- **[Delegación sin spec]** Un coordinador podría repartir trabajo que nadie
  revisó. → Cada trabajador pasa por el mismo proxy; solo una persona
  aprueba; la tarea puede atarse a un `tasks.md`.

## Migration Plan

No hay migración: este paraguas escribe documentos. Las hijas declaran la
suya. Se archiva cuando sus bloques de `tasks.md` estén marcados, como
`entrega-sin-huecos`.

## Open Questions

- ¿SignPath Foundation acepta a Meltemi? Es una solicitud del propietario
  (`firma-de-plataforma` D4); este plan solo aporta la evidencia de que Orca
  firma así.
- ¿Qué anuncia hoy cada agente por ACP para bifurcar una sesión? Lo mide
  `bifurcar-y-traspasar` contra el crate pineado antes de prometer nada.
- ¿`-C control-flow-guard` cambia el tamaño o el arranque de forma apreciable
  bajo los presupuestos de huella? Lo mide `release-endurecida`.
- ¿La insignia de espera en el icono de la app (escritorio y Android) es
  fiable en las tres plataformas? Si no, se declara por plataforma.
