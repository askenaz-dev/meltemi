# la-familia-como-plataforma

> Vía completa (proposal → design → specs → tasks): una change paraguas, como
> `entrega-sin-huecos`, `actualizacion-de-la-familia` y
> `segunda-lectura-de-orca`. Dice qué es Meltemi como familia —el IDE,
> Meltemi Forge y Meltemi Diagrams—, ordena las changes que conectan las tres
> piezas en cada superficie, y trae una **enmienda fundacional** con la firma
> del propietario como gate. Corrige una omisión de `segunda-lectura-de-orca`,
> que comparó el IDE con Orca función por función y dejó fuera justo lo que
> Orca no tiene.

## Decisiones del propietario

- **2026-12-11.** El plan de la segunda lectura no contempla la conexión con
  Meltemi Forge ni con Meltemi Diagrams, y ese es el valor agregado de Meltemi
  como plataforma. Tiene que entrar.
- **2026-12-11.** La familia lleva **tanda propia, y va segunda**: después de
  la tanda de piso (`release-endurecida`, `guardia-de-diseno`,
  `equipo-despierto`, `recetas-del-sistema`) y antes de la conversación.
- **2026-12-11.** **Forge es el dueño de los cuatro pilares** del harness
  (skills, reglas, hooks y agentes) cuando viajan como perfil. El harness del
  IDE se queda con sus reglas de usuario y de proyecto, y `harness-skills`,
  `harness-hooks` y `harness-subagentes` se retiran.
- **2026-12-11.** Diagrams dentro del IDE es **ver y revisar**: el IDE dibuja
  con el `mdg` instalado y no embebe ni el visor ni el lienzo. Editar se hace
  en Diagrams, a un gesto.
- **2026-12-11.** `meltemi.md` y el rumbo **se enmiendan** para nombrar la
  familia y su bucle. La enmienda viaja aplicada y marcada pendiente hasta la
  firma.

## Why

Las tres piezas existen, se publican y casi no se conocen entre sí:

- **Forge** es un gestor de perfiles para harnesses: la selección versionada
  de skills, reglas, hooks y agentes de un equipo, aplicada por sesión y
  registrada con su huella. Su propia documentación dice el bucle: diseñar
  algo en Diagrams, trabajarlo con el agente del equipo y volver al resultado
  desde el IDE.
- **Diagrams** es diseño como código: un `.meltemi` que se escribe, se ajusta
  en un lienzo y se revisa en git como el resto del trabajo. Su repositorio no
  menciona al IDE ni a Forge.
- **El IDE** ya habla con Forge, pero estrecho. Solo con Claude Code. Con
  panel en el escritorio y JSON crudo en el CLI; la TUI lo tiene reservado y
  el compañero no muestra nada. Los cuatro métodos `forge/*` no tienen JSON
  Schema. La change que lo trajo tiene sus ocho tareas hechas y no está
  verificada, archivada ni en el plan. Y a Diagrams solo se llega a través de
  un perfil de Forge.

Además hay dos caminos para equipar a un agente que nadie reconcilió: el
harness del IDE (reglas, en cuatro ámbitos) y el perfil de Forge (los cuatro
pilares, como plugin por sesión).

Orca tiene plugins, skills repartidos a mano, un gestor de MCP y bots. No
tiene un artefacto de diseño que se revise como código, ni un perfil de
equipo versionado y atado a cada sesión, ni un registro que una el resultado
con el diseño del que partió y con lo que se le dijo al agente. Eso es la
plataforma, y es lo que el gobierno del IDE —proxy, registro, punto de
restauración— vuelve creíble: no solo qué hizo el agente y quién lo aprobó,
sino **con qué diseño empezó, con qué perfil corrió y qué dejó**.

## What Changes

- **El bucle de la familia, dicho y ordenado**: diseñar (Diagrams), equipar
  (Forge), trabajar gobernado (IDE) y volver al resultado (los tres). Cada
  pieza sigue sirviendo sola; juntas cierran el bucle.
- **Ocho changes nuevas en el IDE**, cada una con su propuesta:
  `forge-con-contrato`, `un-solo-dueno-del-harness`,
  `forge-en-las-tres-superficies`, `diagramas-a-la-vista`,
  `revisar-el-diagrama`, `perfil-en-todo-el-metodo`,
  `del-diseno-al-resultado` y `forge-para-mas-agentes`.
- **Lo que tienen que ofrecer Forge y Diagrams**, nombrado por repositorio
  para que cada uno abra su change: un contrato JSON versionado, perfiles para
  más harnesses, y una salida estable de `mdg` para dibujar y comparar.
- **La postura sobre el harness**: un solo dueño por pilar, como requisito de
  `agent-harness`.
- **La postura sobre los diagramas**: se ven y se revisan en el IDE, se editan
  en Diagrams, como requisito de `edit-surface`.
- **La enmienda fundacional**: `rumbo/product.md` y `meltemi.md` nombran la
  familia y el bucle. Aplicada y marcada pendiente; la firma es gate de
  archivo de este paraguas.
- **El orden**: la tanda de la familia entra segunda en el orden declarado
  por `segunda-lectura-de-orca`, y las tandas siguientes se corren una.

## Capabilities

### New Capabilities

- Ninguna en este paraguas. `forge-con-contrato` archiva
  `perfiles-forge-por-sesion` y con ello nace `forge-sessions`;
  `diagramas-a-la-vista` creará `diagram-view`.

### Modified Capabilities

- `agent-harness`: + requisito «Cada pilar del harness tiene un solo dueño».
- `edit-surface`: + requisito «Los diagramas se ven y se revisan; se editan en
  Diagrams».

## Impact

- Archivos de este paraguas: `.meltemi/rumbo/product.md` y `meltemi.md`
  (enmienda), `docs/plan-de-cambios.md`, `.meltemi/changes/<ocho>/proposal.md`,
  y una nota en el design de `segunda-lectura-de-orca`.
- Cero código, cero dependencias, cero RPC en este paraguas.
- Otros repositorios: Forge y Diagrams reciben trabajo que este paraguas solo
  nombra; sus changes se abren y se aprueban allí.
- Riesgo: acoplar el IDE a dos productos y perder el agnosticismo (§5). El
  IDE sigue completo sin Forge y sin Diagrams; cada integración se anuncia por
  capacidad y degrada con palabras cuando la pieza no está.
- Riesgo: que la plataforma sea solo para Claude Code. `forge-para-mas-agentes`
  está en el orden, y mientras no aterrice el límite se dice donde se elige el
  perfil.

## Fuera de alcance

- Embeber el visor o el lienzo de Diagrams en el IDE: unos 21 MB contra un
  instalador de 4,9 MB, y el rumbo dice que el IDE no es un editor general.
- Cuentas, sincronización o publicación de Diagrams desde el IDE: el daemon
  no tiene red (§3). Lo que necesita cuenta lo hacen `mdg` y Forge, con la
  sesión del usuario.
- Un marketplace de perfiles o de skills: el rumbo lo excluye.
- Escribir las changes de Forge y de Diagrams en sus repositorios.
- Reconciliar FDH (la fábrica en Go) con Meltemi Forge: son proyectos
  distintos y esa alineación tiene su propio dueño.
