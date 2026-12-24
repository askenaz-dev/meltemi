# configuracion-con-lo-suyo

> Vía completa: añade un ámbito al harness, enmienda una guarda que toca credenciales
> y cambia el contrato y las cuatro superficies. Nace del análisis
> `docs/research/replanteo-sesiones-y-flota-2026-12-18.md` (secciones 1.2, 3 y 5.2).
> Depende de `flota-en-arbol` (el árbol y el nombre de la configuración) y se cruza
> con `entrar-desde-la-flota` (el inicio de sesión). Enmienda la guarda D4 de
> `adaptadores-propios-acp` y el D7 de `modos-de-autonomia`. `sesion-a-medida`
> hereda de lo que aquí se define.

## Why

El mantenedor pidió que cada configuración de un agente —cuenta A, cuenta B, clave
de API— lleve lo suyo. Hoy una configuración es un nombre, un agente y un entorno.
Leído el código, de ella no cuelga nada más:

**1. El harness no llega a una cuenta.** El eje específico del harness solo acepta
ids del catálogo (`core/meltemid/src/harness.rs:157-163, 243`). No hay dónde
escribir una regla para «Trabajo» que no rija en «Personal».

**2. Las reglas de usuario se escriben en una sola carpeta.** El destino se calcula
con el entorno del daemon (`user_scope.rs:141-154`), y para Claude Code es siempre
`~/.claude/CLAUDE.md` (`data/context-targets.toml:43-47`). Una cuenta vinculada
arranca con su variable de contexto apuntando a una carpeta propia, que nace vacía
(`server.rs:3062-3063`). Se infiere, sin haberlo probado, que esa cuenta no lee las
reglas, los ajustes ni las skills de la carpeta predeterminada.

**3. Los valores por defecto no tienen dónde vivir.** Un perfil escrito a mano
admite modelo y esfuerzo, pero el almacén de cuentas vinculadas solo guarda nombre,
agente y entorno (`subscriptions.rs:68-98, 109-128`). La autonomía, los servidores
MCP y el perfil de Forge no se pueden declarar por cuenta en ningún sitio.

**4. Una clave de API no se puede usar.** El adaptador de Claude rehúsa toda
credencial que no sea la sesión iniciada (`claude/surface.rs:82-87`), para que una
suscripción nunca pase a cobrar por clave en silencio. La guarda protege bien y no
distingue: tampoco deja pasar a quien quiere pagar por uso y lo declara.

**5. Un proyecto puede redefinir una cuenta.** Un `[[fleet.profile]]` del
`.meltemi/config.toml` de un repositorio se fusiona por nombre y gana al del usuario
(`config.rs:508-538, 756-763`). Cuanto más cuelgue de una configuración, más pesa.

Y un defecto leído, no probado: el harness resuelve por nombre antes de filtrar por
agente (`harness.rs:201-219, 343-347`). Con una regla del mismo nombre en dos
agentes, uno de ellos se queda sin la suya.

## What Changes

- **Un quinto ámbito de harness: usuario × configuración.** Vive en la raíz del
  usuario. Precedencia: usuario < usuario × agente < usuario × configuración <
  proyecto < proyecto × agente. No existe proyecto × configuración. Ninguna regla de
  una configuración entra a un archivo del repositorio.
- **Las reglas de usuario llegan a la carpeta de cada configuración.** El destino se
  calcula con el entorno con que se lanza esa configuración. Cada destino pide su
  consentimiento. Con él, el bloque se pone al día al arrancar la sesión.
- **Valores por defecto de la configuración**: modelo, esfuerzo, autonomía,
  servidores MCP y perfil de Forge. La sesión los hereda a la vista y puede
  cambiarlos. La autonomía por defecto llega hasta «Autónomo»; `full` se rehúsa.
- **Acceso declarado.** Una configuración dice «Cuenta» o «Clave de API». La guarda
  del adaptador pasa de «solo la sesión iniciada» a «solo el acceso declarado», en
  los dos sentidos. Toda pantalla que nombra una configuración de clave dice «cobra
  por uso».
- **Meltemi nombra la clave y no la guarda.** La guarda el CLI en su carpeta, o la
  configuración nombra una variable de entorno. En una configuración de cuenta,
  la variable de clave del proveedor no llega al agente.
- **Lo que cuelga de una configuración solo se lee del ámbito de usuario.** Un
  proyecto no declara acceso, autonomía ni valores por defecto, ni redefine una
  configuración del usuario.
- **El nodo de la configuración en la flota** muestra su acceso, su carpeta, su
  harness con el estado del destino y sus valores por defecto.
- **El harness filtra antes de resolver.** Cambian la nota legal de Claude Code en
  el registro y `rumbo/structure.md`, que pasa de cuatro ámbitos a cinco.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `agent-harness`: el quinto ámbito y la resolución por destinatario.
- `context-projection`: el destino por configuración y su puesta al día al arrancar.
- `fleet-catalog`: acceso declarado, clave nombrada, valores por defecto y la
  frontera del ámbito de usuario.
- `own-adapters`: la guarda de superficie compara con el acceso declarado.
- `mcp-passthrough`: los servidores que una configuración entrega por defecto.
- `session-history`: el acceso con que corrió una sesión.
- `gui-shell`, `tui-shell`, `cli-contract`, `mobile-companion`: el nodo, sus
  valores y la frase «cobra por uso» en cada superficie.

## Impact

- `core/meltemid/src/{harness,user_scope,config,subscriptions,levels,fleet,
  free_session,server}.rs`, `core/meltemid/data/{fleet-registry,context-targets}.toml`,
  `core/meltemi-adapters/src/claude/{surface,mod}.rs`, `core/mock-provider`,
  `proto/`, `tui/`, `desktop/ui/` (escritorio y Android).
- `.meltemi/rumbo/structure.md`, `docs/harness.md`, `docs/agentes.md`,
  `docs/sesion-libre.md` y sus pares en español.
- Sin dependencias nuevas y sin red. La constitución no cambia: §2 es el marco, y
  por eso el acceso lleva una revisión independiente antes de ofrecerse.
- Seis entregas. La primera mide con el CLI real y no promete nada antes.

## Fuera de alcance

- **El árbol, el nombre libre y crear o borrar una configuración**: `flota-en-arbol`.
- **El botón, la terminal y el estado del inicio de sesión**:
  `entrar-desde-la-flota`. Aquí solo se añade al registro el gesto de clave.
- **Elegir servidores MCP y skills por sesión**: `sesion-a-medida`.
- **Pedir, pegar, guardar o validar una clave.** Nunca (§2). Tampoco se lee el
  consumo ni el saldo del proveedor, ni se cambia de cuenta al llegar al límite.
- **Copiar a una configuración los ajustes o las instrucciones propias** de la
  carpeta predeterminada. Son del CLI y de la persona.
- **Un ámbito proyecto × configuración.** Un repositorio no nombra la cuenta de nadie.
- **«Sin preguntas» como valor por defecto.** Es la frontera de `modo-sin-preguntas`.
- **Un tope de gasto por configuración.** La ayuda del CLI de Claude trae
  `--max-budget-usd`. Propuesta futura: `tope-de-gasto-por-clave`.
- **Quitar los perfiles que declara un proyecto.** Aquí solo dejan de pisar a los
  del usuario; lo demás es de `reglas-de-un-repositorio-ajeno`.
