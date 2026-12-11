# delegacion-gobernada

> Vía completa: una capability nueva. Decisión del propietario del
> 2026-12-11: la delegación entre agentes entra, **gobernada**. Nace de la
> segunda lectura de Orca (`docs/research/comparativo-orca-2026-12-11.md`,
> brecha DG-1). Paraguas: `segunda-lectura-de-orca`. Es la apuesta grande del
> plan y va última. Depende de `mcp-stdio-passthrough` y de
> `calle-lista-para-trabajar`.

## Why

Meltemi reparte trabajo entre agentes de dos maneras, las dos decididas por
una persona: despacha una tarea a una calle, o pone a varios agentes a
competir por la misma. Lo que no puede ocurrir es que **un agente pida
ayuda**: que parta una tarea grande, entregue los pedazos a otros y recoja
los resultados.

Orca lo hace, y es su feature más vistosa: un coordinador arranca
trabajadores en sus worktrees y estos le reportan por un buzón. Pero lo hace
sobre su piso: acceso total por defecto y sin registro de quién aprobó qué.
Un árbol de seis agentes sin gobierno es exactamente lo que Meltemi existe
para evitar.

La frase de la marca es «un rumbo, muchas velas». Hoy las velas las iza
siempre una persona. Esta change deja que las ice un agente, sin soltar el
timón.

## What Changes

- **Tres herramientas, por el estándar**: el daemon ofrece a una sesión un
  servidor MCP por stdio (§6), mediante un ayudante del propio CLI que habla
  con el socket local. Sin puerto (§3). Las herramientas son delegar una
  tarea, reportar un resultado y preguntar a la persona.
- **Un trabajador es una sesión como cualquier otra**: su calle preparada, su
  punto de restauración, su registro, el mismo proxy de permisos. El
  coordinador no hereda ni concede permisos: **solo una persona aprueba** lo
  que un trabajador pide, y lo hace en la bandeja de siempre.
- **El buzón está en el registro**: cada delegación, cada reporte y cada
  pregunta es un evento del log apend-only de las sesiones implicadas. No hay
  una base aparte.
- **Cotas declaradas y configurables**: profundidad de delegación,
  trabajadores simultáneos por coordinador e intentos por tarea antes de
  cortar el circuito. Superarlas se rehúsa con el número delante.
- **Spec-first a un gesto**: una tarea delegada puede nombrar una tarea de un
  `tasks.md`; entonces hereda su trazabilidad y su commit por tarea. No es
  obligatorio: el rumbo pide que la disciplina sea el camino corto, no el
  peaje.
- **El árbol se ve**: en la sesión del coordinador, sus trabajadores con su
  estado, lo que esperan y su resultado; cada uno lleva a su sesión. Lo mismo
  en la TUI, y un verbo del CLI para listar y detener.
- **Detener es de la persona**: detener al coordinador ofrece detener también
  a sus trabajadores, y nunca da por detenido un proceso que no comprobó.
- **Medida**: con el agente simulado en CI, y con dos agentes reales en una
  corrida manual con su informe.

## Diseño

- El árbol de trabajadores es una lista con jerarquía por sangría y por
  nombre accesible; se recorre con el teclado y cada fila dice su estado con
  glifo y palabra.
- Las peticiones de permiso de un trabajador aparecen en la bandeja con el
  nombre del trabajador **y** del coordinador: la persona sabe a quién le está
  diciendo que sí.
- Nada en el árbol se mueve mientras se decide un permiso (regla vigente).
- Un indicador ambiental por vista: el del coordinador resume el de sus
  trabajadores.
- Con muchos trabajadores, la lista se virtualiza y la cabecera dice la
  cuenta por estado.

## Capabilities

### New Capabilities

- `agent-delegation`: qué puede pedir un agente al plano de control, con qué
  cotas, cómo queda registrado y quién decide.

### Modified Capabilities

- `mcp-passthrough`: + el servidor propio, declarado y visible como cualquier
  otro.
- `worktree-orchestration`: + la calle de un trabajador y su ciclo de vida.
- `permission-rules`: + la procedencia de una petición (trabajador y
  coordinador) y la regla de que un agente no aprueba por otro.
- `session-history`: + los eventos de delegación.
- `gui-shell`, `tui-shell` y `cli-contract`: + el árbol y el verbo.

## Impact

- Archivos: `core/meltemid/` (módulo nuevo, registro, worktrees, MCP),
  `proto/schemas/v1`, `tui/` (ayudante MCP y vistas),
  `desktop/ui/src/lib/views/SessionDetail.svelte`, `core/mock-agent/` (guion
  de coordinador y trabajador), `docs/`.
- Dependencias: el design decide si el servidor MCP por stdio se escribe a
  mano sobre el JSON-RPC que el workspace ya tiene o pide un crate; si lo
  pide, se justifica (§10).
- Riesgo: un árbol que crece y gasta la cuota del usuario. Cotas bajas por
  defecto y la cuenta siempre visible.
- Riesgo: un coordinador que se queda esperando a un trabajador muerto. El
  corte de circuito y la consulta de vida que `watch` ya usa.
- Riesgo: inyección por el texto de un reporte. Un reporte es datos para el
  coordinador y se sanea como todo texto de agente que llega a una pantalla;
  no es una instrucción para el plano de control.

## Fuera de alcance

- Que un coordinador apruebe permisos de sus trabajadores, ni con un ajuste.
- Trabajadores en otra máquina.
- Bots con nombre, memoria propia, agendas o disparadores por una nube.
- Un lenguaje de flujos o dependencias entre tareas más allá de lo que
  `tasks.md` ya expresa.
- Exponer el resto del CLI como herramientas: la receta de «el CLI como
  herramienta» ya existe y es otra cosa.
