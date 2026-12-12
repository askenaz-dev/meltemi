# segunda-lectura-de-orca

> Vía completa (proposal → design → specs → tasks): una change paraguas, como
> `entrega-sin-huecos` y `actualizacion-de-la-familia`. No implementa una
> feature: ordena lo que la segunda lectura de Orca deja por hacer, fija la
> regla de diseño que toda change de superficie de este plan cumple, y nombra
> las catorce changes nuevas con su propuesta escrita. Fuente:
> `docs/research/comparativo-orca-2026-12-11.md`.

## Decisiones del propietario

- **2026-12-11.** Estudiar Orca con ingeniería inversa (REA) para mejorar el
  escritorio y el compañero móvil, y que toda mejora de superficie respete
  buenas prácticas de diseño (habilidad `ui-ux-pro-max`). Plan detallado en
  artefactos del método.
- **2026-12-11.** La delegación entre agentes entra, **gobernada**: cada
  trabajador es una sesión normal en su calle y solo una persona aprueba.
- **2026-12-11.** Las sesiones con agenda se resuelven con **el planificador
  del usuario** y una receta probada; el daemon no gana un planificador.
- **2026-12-11.** El compañero móvil **conserva sus cuatro verbos**; se pule
  dentro del límite y no hay enmienda fundacional.
- **2026-12-11.** Este paraguas lleva sus cuatro artefactos; cada change hija
  nace con `proposal.md` y recibe design, specs y tasks al llegar al frente.

## Why

El comparativo del 2026-09-24 ordenó 40 changes; 17 ya aterrizaron y 23
siguen abiertas. En dos meses y medio Orca pasó de «27 agentes en un terminal»
a un daemon con clientes, conversación propia por ACP, orquestación, bots,
móvil casi completo y un catálogo de 47 agentes. Hacía falta volver a mirar, y
esta vez con dos cosas que la primera no tuvo:

- **Los artefactos que Orca publica**, medidos con REA, y los de Meltemi con
  la misma vara. De ahí salen hechos que el fuente no da: Orca entrega su
  runtime sin endurecer y firma Windows con SignPath Foundation; Meltemi
  entrega 45 veces menos bytes y tiene Control Flow Guard apagado en Windows.
- **Una lente de diseño explícita.** El propietario pide que ninguna mejora de
  superficie entre sin pasar por reglas de diseño comprobables. Hoy el design
  system es normativo, pero su cumplimiento se mira a mano.

La lectura encuentra dieciocho brechas nuevas que ninguna change abierta
cubre. Caben todas en la constitución; una pide reencuadre (agendas) y otra
pide confianza explícita (preparar un worktree con un comando del
repositorio). Lo que no cabe —bots por una nube, hooks en la configuración del
agente, uso leído con el token del llavero, acceso total por defecto— queda
escrito como postura.

## What Changes

- **Un informe versionado** con lo medido, las brechas verificadas contra el
  árbol, lo que no se copia y la lente de diseño:
  `docs/research/comparativo-orca-2026-12-11.md`.
- **Una regla de diseño para toda change de superficie de este plan**: la
  lista de entrega (contraste, foco, objetivos, arrastre con alternativa,
  errores que persisten, movimiento, medidas táctiles y zona segura), como
  requisito de `gui-shell` y de `mobile-companion`. La change
  `guardia-de-diseno` la vuelve comprobación automática.
- **Catorce changes nuevas**, cada una con su propuesta:
  `release-endurecida`, `guardia-de-diseno`, `equipo-despierto`,
  `recetas-del-sistema`, `turno-que-se-resume`, `compositor-con-memoria`,
  `orientarse-en-el-transcript`, `visto-y-pendiente`,
  `diff-que-se-deja-leer`, `calle-lista-para-trabajar`,
  `bifurcar-y-traspasar`, `conexion-en-calma`, `companero-que-avisa-bien` y
  `delegacion-gobernada`.
- **Un orden único** que intercala esas catorce con las que ya estaban
  abiertas, en cinco tandas, declarado en `docs/plan-de-cambios.md`.
- **Ninguna change abierta cambia de alcance.** Lo que esta lectura aporta a
  cada una queda anotado en el informe para su design.

## Capabilities

### New Capabilities

- Ninguna en este paraguas. `delegacion-gobernada` creará `agent-delegation`
  con sus propios artefactos.

### Modified Capabilities

- `gui-shell`: + requisito «Lista de entrega de diseño de la superficie de
  escritorio».
- `mobile-companion`: + requisito «Lista de entrega de diseño del compañero».

Las demás capabilities que tocan las hijas (`release-distribution`,
`daemon-lifecycle`, `attention-notices`, `worktree-orchestration`,
`session-history`, `remote-access`, `tui-shell`, `cli-contract`,
`mcp-passthrough`, `permission-rules`) llevan sus deltas en cada hija.

## Impact

- Archivos de este paraguas: `docs/research/comparativo-orca-2026-12-11.md`,
  `docs/plan-de-cambios.md`, `.meltemi/changes/<catorce>/proposal.md`.
- Cero código, cero dependencias, cero RPC en este paraguas.
- Riesgo: un plan largo que envejece. Mitigación: las hijas solo tienen
  propuesta; el design de cada una se escribe contra el árbol del día en que
  le toca, y el orden admite desviaciones anotadas.
- Riesgo: que la regla de diseño se quede en papel. Mitigación:
  `guardia-de-diseno` va segunda en el orden, antes de cualquier change de
  superficie de este plan.

## Fuera de alcance

- Implementar cualquiera de las catorce: cada una es su change, su rama y su
  PR.
- Enmendar la constitución o el rumbo: nada de este plan lo pide.
- Bots, conectores y webhooks por una nube; hooks en la configuración del
  agente; uso por la API del proveedor; terminal embebida; navegador
  embebido; «computer use»; emulador móvil; motor de dictado propio;
  telemetría; puertos de red. La razón de cada uno está en la sección 6 del
  informe.
- iOS: el compañero sigue siendo Android primero.
