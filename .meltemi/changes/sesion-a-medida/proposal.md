# sesion-a-medida

> Vía completa: cambia qué recibe el agente al arrancar, el contrato y las cuatro
> superficies, y toca una decisión escrita del mantenedor. Nace del análisis
> `docs/research/replanteo-sesiones-y-flota-2026-12-18.md` (secciones 1.4, 3 y 5.3).
> Absorbe `mcp-a-la-vista`, que solo existe como nombre en `docs/plan-de-cambios.md`
> y en `segunda-lectura-de-orca`: nunca tuvo propuesta. Depende de
> `configuracion-con-lo-suyo` (de dónde hereda la sesión), de
> `conversacion-que-continua` (retomar) y de `paneles-a-un-gesto` (la pestaña
> «Sesión»). Toca el D3 de `la-familia-como-plataforma` y `un-solo-dueno-del-harness`.

## Why

El mantenedor pidió que todo se configure por sesión: agente, esfuerzo, harness,
skills y servidores MCP. El agente, el modelo, el esfuerzo y la autonomía ya se
eligen. Lo demás, leído el código, no:

**1. Los servidores MCP son los mismos para toda sesión.** La sesión recibe la lista
entera de la configuración de usuario y de proyecto
(`core/meltemid/src/free_session.rs:201`). No hay forma de dejar uno fuera.

**2. No se ve qué recibió el agente.** La única huella es una línea del registro con
los nombres (`desktop/ui/src/lib/views/SessionDetail.svelte:118-119`). El CLI de
Claude anuncia en su primer evento qué servidores conectó, qué skills y qué plugins
cargó (`core/meltemi-adapters/src/claude/wire.rs:297-303`), y el adaptador solo lee
de ahí la credencial, el modelo y el modo.

**3. Un repositorio puede hacer que arranque un comando.** Un `[[mcp.servers]]` del
`.meltemi/config.toml` de un proyecto entra a la lista y gana por nombre al del
usuario (`config.rs:684-724`). El agente lanza ese comando al arrancar. Lanzar un
servidor no es una llamada de herramienta, así que no pasa por el proxy de permisos.
Leído, no ejecutado contra un repositorio de prueba.

**4. Las skills solo llegan con un perfil de Forge**, y solo con el adaptador de
Claude (`forge.rs:136-140, 155-161`; `claude/mod.rs:879-886`). Una configuración
creada desde Meltemi corre con una carpeta propia que nace vacía
(`server.rs:3062-3063`): se infiere que no ve las skills que la persona ya tiene en
su carpeta predeterminada. El 11 de diciembre se decidió que así fuera: skills,
hooks y agentes especialistas, solo por un perfil. El producto promete que el IDE
queda completo sin Forge.

**5. Los servidores que el agente trae por su cuenta también entran**, y nada lo
dice. El adaptador no pide al CLI que use solo los que Meltemi le entrega
(`claude/mod.rs:935-943`).

## What Changes

- **Los servidores MCP se eligen por sesión.** La sesión parte de lo que su
  configuración entrega por defecto y los enciende o apaga con un interruptor, al
  crearla y después.
- **Un servidor que declara el proyecto espera a que la persona lo acepte**, con su
  comando a la vista. Se acepta por su contenido; si cambia, vuelve a esperar.
- **Se ve lo que el agente dijo que cargó**: cada servidor con su estado al
  arrancar y cada skill, tal como el CLI lo anuncia.
- **Los servidores propios del agente se ven** y, donde el CLI lo permite, la sesión
  puede dejarlos fuera.
- **Skills por sesión** (pregunta P1). Sin perfil de Forge, la persona elige entre
  las skills que ya están en disco y Meltemi las entrega para esa sesión por la
  bandera oficial del CLI. Meltemi no crea, edita ni guarda skills. Con perfil de
  Forge, las fija el perfil.
- **Cada ajuste dice cuándo rige.** La autonomía, ya. El modelo y el esfuerzo, en el
  siguiente turno si el agente lo permite. Servidores MCP, skills y reglas, al
  retomar. Agente, configuración y perfil de Forge no se cambian en una conversación.
- **Lo elegido se guarda con la conversación** y cada tramo que la retoma arranca
  con ello.
- **La pestaña «Sesión»** del panel lateral reúne con qué corre la conversación. El
  compositor de «Nueva sesión» gana las fichas de servidores MCP y de skills.
- **Paridad**: TUI y CLI eligen y leen lo mismo. El teléfono lo lee.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `mcp-passthrough`: elección por sesión, aceptación de lo que declara el proyecto,
  servidores propios del agente y lo que se ve.
- `acp-session`: lo que la sesión hereda, lo que elige y cuándo rige cada ajuste.
- `agent-harness`: las skills de una sesión sin perfil.
- `own-adapters`: lo que el adaptador anuncia y las skills como plugin de sesión.
- `session-history`: lo elegido persiste con la conversación.
- `gui-shell`, `tui-shell`, `cli-contract`, `mobile-companion`: las fichas, la
  pestaña «Sesión», los verbos y la lectura en el teléfono.

## Impact

- `core/meltemid/src/{free_session,server,acp,config,mcp,session_index}.rs`, un
  módulo nuevo para las skills, `core/meltemi-adapters/src/claude/`,
  `core/mock-provider`, `core/meltemid/data/fleet-registry.toml`, `proto/`, `tui/`,
  `desktop/ui/` (escritorio y Android), `docs/`.
- Sin dependencias nuevas y sin red. La constitución no cambia. Meltemi no escribe
  en la configuración del agente: todo viaja por banderas de lanzamiento y por ACP.
- `docs/plan-de-cambios.md` retira `mcp-a-la-vista`. Si P1 es (a), el delta
  `agent-harness` de `la-familia-como-plataforma` y la propuesta
  `un-solo-dueno-del-harness` cambian una frase.
- Seis entregas. La primera mide con el CLI real y no promete nada antes.

## Fuera de alcance

- **Crear, editar, versionar o distribuir skills.** Es de Forge. Tampoco hooks ni
  agentes especialistas por sesión: siguen llegando solo por un perfil.
- **Instalar o declarar servidores MCP desde la interfaz.** Se declaran en
  `config.toml`, como hoy. Propuesta futura: `servidores-mcp-desde-la-interfaz`.
- **Iniciar sesión en un servidor MCP remoto.** Lo hace el CLI del agente.
- **Vigilar la salud de un servidor durante la sesión.** Se muestra su estado al
  arrancar, que es lo que el CLI anuncia.
- **Skills y servidores MCP por sesión en Codex.** `codex --help` 0.77.0 no trae
  bandera de skills, y MCP es de `codex-reanudar-y-mcp`. El perfil en más agentes es
  de `forge-para-mas-agentes`.
- **Lo demás que trae un repositorio** (`.meltemi/harness/`, el resto de
  `config.toml`): `confianza-del-proyecto`, que anotó
  `reglas-de-un-repositorio-ajeno`.
- **Cambiar de agente o de configuración en una conversación**:
  `bifurcar-y-traspasar`.
- **Apagar una skill que el agente carga por su cuenta**, mientras no se mida una
  vía oficial para una sola. Si no existe, queda como propuesta futura.
