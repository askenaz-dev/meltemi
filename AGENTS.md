# Meltemi — contexto para agentes

La constitución y el rumbo se **proyectan automáticamente** al bloque gestionado al pie de este archivo (`meltemi project`, dogfooding de meltemi.md §2.8); no los copies a mano. Todo lo que está fuera del bloque es contexto operativo mantenido a mano.

## Qué es este proyecto

Meltemi: plano de control spec-driven open source (Apache 2.0) que orquesta agentes de codificación externos vía ACP. Daemon headless `meltemid` (Rust) + TUI `meltemi` + GUI Tauri (fase 2). Documento fundacional: `meltemi.md` (v1.7 enmendada; la v1.7, de `modo-sin-preguntas`, ratificada el 2026-12-21; ratificación de v1.2 a v1.6 pendiente del mantenedor fundador: la de v1.5 es gate de archivo de `lanzador-conversacional` y la de v1.6, de `la-familia-como-plataforma`; base v1.0 y constitución/rumbo ratificados 2026-07-11). La edición de código es *utilitaria al servicio del bucle agéntico*, acotada por la spec de gobernanza `edit-surface`; el compañero móvil (fase 3) está acotado por `mobile-companion`. Backlog maestro: `docs/plan-de-cambios.md`.

Workspace Cargo en la raíz: `core/meltemid` (daemon), `core/meltemi-spec` (motor de specs), `core/mock-agent` (agente ACP simulado para e2e), `proto/meltemi-proto` (tipos del contrato), `tui/` (binario `meltemi`: CLI scriptable + TUI). Toolchain pineado en `rust-toolchain.toml` (1.97.0).

En el workspace de la familia, este repo se clona en `repositories/ide` junto a Web, Forge y Diagrams. También se puede clonar y desarrollar por separado.

## Reglas no negociables (constitución — resumen operativo)

1. **Spec-first**: nada se implementa sin propuesta de cambio aprobada en `openspec/changes/` (método actual; ver bootstrap abajo). Los escenarios de las specs son la definición de "terminado".
2. **Juego limpio**: solo binarios oficiales de agentes con su propia auth. Prohibido leer/almacenar credenciales ajenas o suplantar clientes.
3. **Seguridad**: daemon solo en socket local; deny-by-default sin cliente; sin puertos de red, jamás.
4. **Paridad de núcleo**: ninguna feature del daemon accesible desde una sola superficie.
5. **Calidad**: `cargo clippy -- -D warnings`, `cargo fmt --check` y tests verdes en las 3 plataformas antes de merge. Windows es primera clase.
6. **Sin telemetría**: métricas solo locales; cualquier telemetría futura es opt-in y especificada antes de existir.

## Convenciones

- **Idiomas**: artefactos del método en español neutro; código, identificadores, strings del contrato `proto/` y mensajes de commit en inglés.
- **Commits**: atómicos, uno por tarea, con referencia `(<change> <tarea>)`. **Sin trailers de co-autoría.**
- **Versión**: cada push a `main` con CI verde publica automáticamente su SHA (`release-automatica-main`). CI asigna patch por historia first-parent, reserva un tag y estampa solo el checkout de build: no crear commits de bump ni PRs de release. Minor/major se declaran deliberadamente en la base; reintentos conservan tag y versión. Ver `docs/versionado.md` y `docs/release.md`.
- **Dependencias**: mínimas, pineadas, justificadas en el design de su change (auditoría con cargo-deny en CI).
- **Licencia**: Apache-2.0; todo archivo fuente lleva cabecera SPDX (`docs/politica-spdx.md`).
- **Tests e2e**: siempre contra repos fixture temporales, nunca contra la raíz de este repo. En CI se usa `mock-agent`, nunca agentes reales ni red.

## Bootstrap del método — etapa 1 cerrada

El motor de specs de fase 1 está operativo y hospeda las specs del propio proyecto: la **verdad viva vive en `.meltemi/specs/`** y el histórico en `.meltemi/changes/archive/` (migrados desde `openspec/` con verificación del motor, `migracion-openspec-a-meltemi`). El método del proyecto son los comandos de Meltemi (`propose`/`plan`/`review`/`verify`/`archive`/`implement`) sobre `.meltemi/`; toda enmienda fundacional entra como change en `.meltemi/changes/`. El árbol `openspec/` se conserva como histórico consultable hasta que el mantenedor confirme su retiro físico (design D3 de la migración; D9 de `fase-0-fundacion` cumplido).

## Referencias

- `meltemi.md` — visión y decisiones D1–D6
- `.meltemi/constitution.md` + `.meltemi/rumbo/{product,tech,structure}.md`
- `docs/plan-de-cambios.md` — backlog ordenado de changes
- `docs/research/integracion-agentes.md` — matriz de integración por agente (interno)

<!-- meltemi:context:begin sha256=9187752d3c4f2865e5168c19dac7390b6896ad2063cc87dee5a0fcd51268303e -->
# Meltemi — contexto proyectado

_Compilado desde `.meltemi/` por `meltemi project`. El contenido del bloque gestionado se regenera; no editarlo a mano._

## Constitución

# Constitución de Meltemi

> **Estado: RATIFICADA v1.0** — 11 de julio de 2026, por Guillmar Ortiz (`fase-0-fundacion` 1.2).
> Estos son los principios no negociables del proyecto. Se inyectan como contexto en toda propuesta de cambio y en toda sesión de agente que trabaje sobre este repositorio. Toda modificación de este documento requiere una propuesta de cambio aprobada.

> **§3 ratificado el 11 de diciembre de 2026 por Guillmar Ortiz** (continuidad-entre-dispositivos).

> **§3 enmendado y ratificado el 21 de diciembre de 2026 por Guillmar Ortiz** (modo-sin-preguntas): la persona puede renunciar, para una sesión concreta, a la aprobación de lo irreversible.

## Principios

### 1. Spec-first, proporcional
Ninguna funcionalidad se implementa sin una propuesta de cambio aprobada (proposal → design → specs → tasks). Los cambios triviales usan la vía rápida (`fast-forward`: todos los artefactos de una vez), nunca la vía nula. Los escenarios de las specs son la definición de "terminado": cada escenario debe quedar cubierto por un test o una verificación documentada.

### 2. Juego limpio — innegociable
Meltemi ejecuta únicamente los binarios oficiales de los agentes, con la autenticación que cada agente gestiona. Prohibido: leer, almacenar o reutilizar credenciales de agentes; suplantar el tráfico o la identidad de otro cliente; empaquetar agentes de terceros sin permiso expreso de su licencia. Ante la duda, la respuesta es no.

### 3. Seguridad por defecto
El daemon escucha en un socket local con permisos exclusivos del usuario. Los clientes remotos acceden al puente por SSH autenticado y cifrado. La ruta directa en la red local funciona sin cuenta Meltemi. El usuario puede habilitar un conector en su equipo para transportar un canal SSH mediante un relé de Meltemi. El conector inicia conexiones salientes y el equipo autoriza cada dispositivo expresamente. Sin cliente efectivo conectado se deniegan las peticiones según la gracia vigente. Los agentes operan en worktrees aislados. Las acciones con efectos externos irreversibles requieren aprobación explícita incluso en modo autónomo. La persona puede renunciar a esa aprobación para una sesión concreta, con un acto explícito e informado que queda en el registro. La renuncia no es un valor por defecto, no se lee de ningún archivo, no se hereda y no levanta lo que la persona denegó por escrito ni protege menos los archivos que dicen qué se concede.

### 4. Paridad de núcleo
Toda capacidad nueva del daemon debe ser consumible desde la TUI y la GUI por igual. Está prohibido añadir al daemon funcionalidad accesible desde una sola superficie.

### 5. Agnosticismo de agente y de modelo
El núcleo no asume ningún proveedor. Ninguna dependencia del workspace puede requerir una cuenta o clave de un proveedor concreto para compilar o pasar los tests (los tests e2e usan el agente simulado).

### 6. Estándares abiertos primero
ACP para pilotar agentes, MCP para herramientas, LSP para inteligencia de código, JSON-RPC 2.0 para transporte. Antes de inventar un protocolo o formato propio, hay que demostrar por escrito que ningún estándar abierto lo cubre.

### 7. Calidad verificable
`cargo clippy -- -D warnings`, `cargo fmt --check` y la suite de tests deben pasar en las tres plataformas (Windows, macOS, Linux) antes de cualquier merge. Windows es plataforma de primera clase, no un puerto posterior.

### 8. Trazabilidad
Un commit atómico por tarea; el mensaje referencia la change y la tarea (`fase-0-fundacion 3.2`). Cada línea de código debe poder rastrearse hasta el requisito que la originó.

### 9. Sin telemetría oculta
Toda métrica se calcula en local. Cualquier telemetría futura será opt-in, desactivada por defecto, y su contenido exacto estará especificado públicamente antes de existir.

### 10. Dependencias mínimas y pineadas
Cada dependencia nueva se justifica en el design de la change que la introduce. Versiones pineadas; auditoría de licencias y vulnerabilidades en CI.

### 11. Idioma
Documentación de producto y artefactos del método: español neutro internacional. Código, identificadores, mensajes de commit y comentarios: inglés (el estándar de la comunidad global). Los textos de cara al usuario final se diseñan para internacionalización desde el inicio (español e inglés como primeros idiomas).

### 12. Apache 2.0, para siempre
El núcleo, los clientes y el SDK son Apache 2.0 y no cambiarán de licencia. Ninguna contribución se acepta bajo términos que comprometan esta promesa.

## Rumbo

### product

# Rumbo: Producto

> **Enmienda pendiente de ratificación** — 31 de julio de 2026
> (`lanzador-conversacional`, design D5). El párrafo «Qué es Meltemi» ya no
> presenta la especificación revisada como condición previa, sino el gobierno
> de toda sesión como piso y la disciplina spec-first como el camino más
> corto. La firma del mantenedor fundador es **gate de archivo** de esa change;
> mientras no llegue, ese párrafo está aplicado pero no ratificado. El resto
> del documento sigue ratificado el 11 de julio de 2026.

> **Enmienda pendiente de ratificación** — 11 de diciembre de 2026
> (`la-familia-como-plataforma`, design D9). El párrafo «La familia» es
> nuevo: dice que Meltemi es tres productos con un bucle, y que el IDE nunca
> exige a los otros dos. La firma del mantenedor fundador es **gate de
> archivo** de esa change; mientras no llegue, ese párrafo está aplicado pero
> no ratificado.

**Qué es Meltemi**: el plano de control spec-driven para el desarrollo agéntico. Open source (Apache 2.0), gratuito, de la comunidad. Orquesta los agentes de codificación que el usuario ya tiene (vía ACP y proyección de contexto): toda sesión corre gobernada —proxy de permisos con deny-by-default, registro apend-only y punto de restauración declarado— y sobre ese piso la disciplina spec-first está siempre a un gesto: proponer, planificar y verificar viven en el mismo compositor donde se empieza a trabajar. La especificación revisada es el estándar que Meltemi hace fácil de sostener, no el peaje que impide empezar.

**La familia**: Meltemi es tres productos que sirven solos y cierran un bucle juntos. **Meltemi Diagrams** es el diseño como código; **Meltemi Forge** es el perfil versionado con que un equipo equipa a sus agentes; el **IDE** es la sesión gobernada. Diseñar, equipar, trabajar gobernado y volver al resultado: cada sesión puede decir con qué diseño empezó, con qué perfil corrió y qué dejó. El IDE nunca exige a los otros dos: sin ellos sigue completo, y lo que se integra se anuncia por capacidad.

**Qué NO es**: ni un editor de propósito general (la superficie de código admite edición utilitaria al servicio del bucle agéntico; la autoría sostenida vive en el editor del usuario), ni otro agente de codificación (el motor propio de fase 2 es opcional), ni un servicio en la nube, ni CI/CD, ni un marketplace.

**Continuidad**: el agente y el historial viven en el equipo del usuario. La ruta LAN funciona sin cuenta. El relé optativo requiere una cuenta Meltemi y la autorización del equipo para ese dispositivo.

**Para quién (MVP, en orden)**: (1) el desarrollador individual que ya usa y paga agentes CLI y trabaja en terminal; (2) el tech lead que quiere disciplina de specs sin imponer herramientas; (3) mantenedores open source en bases de código maduras.

**El lema**: "Un rumbo, muchas velas." Una spec clara impulsa cualquier número de agentes, de cualquier fabricante, sin atarse a ninguno.

**Principio comercial**: no hay créditos, ni tarifas, ni lock-in. BYO-agent, BYOK, BYO-modelo.

**Referencia completa**: `meltemi.md` (documento fundacional, versión 0.2).

### structure

# Rumbo: Estructura y convenciones

**Monorepo** (destino; se materializa en `fase-0-fundacion`):

```
meltemi/
├── core/meltemid/     # binario del daemon (Rust)
├── core/mock-agent/   # agente ACP simulado para tests e2e
├── proto/             # JSON Schemas del contrato + crate meltemi-proto
├── tui/               # cliente de terminal `meltemi` (fase 1)
├── desktop/           # cliente GUI Tauri (fase 2)
├── mobile/            # compañero Android (fase 3); reusa el frontend de desktop/
├── sdk/               # SDK público (fase 2)
├── brand/             # identidad visual (V2 vigente; ver brand/README.md)
├── docs/              # documentación y research interno
├── .meltemi/          # constitución, rumbo y (a futuro) specs del propio proyecto
│   └── harness/       # harness de ámbito proyecto (reglas; ver abajo)
└── openspec/          # método SDD actual del proyecto (ver nota de migración)
```

**El harness** (añadido por `harness-global-y-por-agente`, 2026-09-15): lo que
se le dice a todo agente antes de que empiece, en cuatro ámbitos con dos raíces.
Dentro del repositorio viven los dos de proyecto; los dos de usuario viven en el
directorio de configuración, que no es parte del monorepo:

```
<config>/meltemi/harness/rules/<name>/RULE.md                 (1) usuario
<config>/meltemi/harness/per-agent/<id>/rules/<name>/RULE.md   (2) usuario × agente
<repo>/.meltemi/harness/rules/<name>/RULE.md                   (3) proyecto
<repo>/.meltemi/harness/per-agent/<id>/rules/<name>/RULE.md     (4) proyecto × agente
```

Precedencia 1 < 2 < 3 < 4 — lo específico pisa lo general, proyecto pisa
usuario: la misma dirección que ya rige config, permisos y perfiles. El eje por
agente es un **directorio**, no un campo: un directorio es forma, que el daemon
valida; un campo sería semántica, que el daemon no interpreta. `<id>` sale del
catálogo de flota. El formato de `RULE.md` es el de FDH, adoptado entero.

La frontera de escritura es la parte que no se puede relajar: **el harness de
usuario nunca entra a un archivo del repositorio**, y las reglas de proyecto
entran al bloque gestionado como el resto del contexto proyectado. Detalle
completo en `docs/harness.md`.

**Método de trabajo (dogfooding en dos etapas)**: hasta que Meltemi pueda hospedar sus propias specs, el proyecto se desarrolla con OpenSpec (`openspec/changes/`, comandos `/opsx:*`). La constitución y el rumbo ya viven en `.meltemi/` (formato destino). Cuando el motor de specs de fase 1 esté operativo, se migrarán las specs vivas de `openspec/specs/` a `.meltemi/specs/` mediante una change dedicada.

**Convenciones**:
- Changes en kebab-case; un commit atómico por tarea con referencia `(<change> <tarea>)`.
- Código, identificadores y commits en inglés; artefactos del método en español neutro.
- Los escenarios de spec (`#### Scenario:`) son la fuente de los nombres de tests.
- Nada se implementa si no está en la change activa; lo que surja se anota como propuesta futura, no se cuela.

### tech

# Rumbo: Stack técnico y restricciones

**Lenguaje**: Rust estable (toolchain pineado en `rust-toolchain.toml`). Un solo lenguaje de sistemas en todo el producto.

**Arquitectura**: daemon headless `meltemid` (toda la lógica) + clientes finos (TUI `meltemi`, GUI Tauri) vía JSON-RPC 2.0 con delimitación por líneas sobre socket local (UDS 0700 en macOS/Linux; named pipe con ACL de usuario en Windows). El daemon carece de puertos de red. Un componente del cliente puede aceptar SSH en la LAN y, previa activación, conectar por fuera al relé de Meltemi para el mismo puente cifrado.

**Dependencias clave (pineadas)**: `tokio` (runtime async), crate oficial del Agent Client Protocol (integración de agentes), `serde` (tipos del contrato `proto/`), `directories` (rutas por plataforma). Toda dependencia nueva se justifica en el design de su change.

**Contrato**: los JSON Schemas de `proto/` son la fuente de verdad del protocolo daemon↔clientes; los tipos Rust de `meltemi-proto` deben pasar el test de conformidad contra ellos.

**Persistencia**: logs de sesión JSONL apend-only en el directorio de datos del usuario; artefactos del método en `.meltemi/` dentro de cada repositorio.

**Plataformas soportadas**: Windows 10 1809+ / Windows 11, macOS 13+, Linux (glibc mainstream). CI obligatorio en las tres; Windows es primera clase.

**Calidad**: `cargo clippy -- -D warnings`, `cargo fmt --check`, tests por escenario de spec. Los e2e de CI usan `mock-agent` (nunca agentes reales ni red).

**Prohibiciones**: credenciales de agentes (ni leerlas ni tocarlas); transporte de red en el daemon; dependencias que exijan cuentas de proveedores para compilar o testear; features del daemon accesibles desde una sola superficie.

## Cambio activo: abrir-con-lo-tuyo

# abrir-con-lo-tuyo

> Vía completa (proposal → design → specs → tasks), no por el tamaño del
> código —dos plantillas de apertura— sino porque trae una **enmienda de
> rumbo** con ratificación del mantenedor como gate: la terminal integrada
> se declara no-objetivo por escrito. Nace del comparativo con Orca del
> 2026-09-24 (`docs/research/comparativo-orca-2026-09-24.md`, brechas D11 y
> D12). Absorbe las propuestas nombradas allí como `abrir-pr-con` y
> `abrir-terminal-aqui`.

## Why

Orca trae GitHub y Linear dentro de la app (PRs, issues, tableros, revisar y
aprobar) y una terminal WebGL con splits infinitos. Meltemi no va a hacer
ninguna de las dos cosas, y conviene decirlo con la razón: el rumbo declara
«ni CI/CD» y «ni un editor de propósito general», y la constitución §3 no
admite red en el daemon — un cliente de la API de GitHub dentro de Meltemi
sería o red en el daemon o una cuenta que Meltemi gestiona (§2).

Lo que sí cabe, y ya tiene precedente, es **abrir con lo del usuario**:
`desktop/src/fsops.rs:148` ejecuta una plantilla `openWith` para mandar un
archivo al editor del usuario en `archivo:línea`. La misma idea vale para
«abrir la PR de esta calle» con el `gh` del usuario y su sesión (§2: la
herramienta oficial se autentica sola), y para «abrir una terminal aquí» en
el worktree o en la raíz. Cuestan un día y cierran la mitad útil de las dos
features de Orca sin cruzar la frontera.

Queda la postura. Hoy el rumbo no dice nada de terminales; mañana alguien
propondrá embeber una porque «Orca la tiene». Mejor que el «no» esté escrito
antes, con la puerta que sí hay.

## What Changes

- **Plantilla «Abrir PR con…»**: de ámbito usuario, con un default por
  plataforma (`gh pr create --web --head {branch}` desde el directorio de la
  calle); disponible en el menú de una calle con commits en su rama y en la
  cabecera de una sesión que corre en un worktree. Meltemi lanza la
  herramienta y no lee su salida: la PR se abre en el navegador del usuario.
- **«Abrir terminal aquí»**: plantilla con default por plataforma (Windows
  Terminal, Terminal de macOS, la terminal por defecto del escritorio en
  Linux) sobre el worktree o la raíz del proyecto; en la GUI como acción y en
  la TUI como tecla que lanza el mismo comando (cortesía de superficie, no
  deber de paridad: el daemon no gana capacidad).
- **Ambas plantillas se editan en Ajustes** junto a la de «Abrir con…», con
  la misma regla: se ejecuta lo que el usuario escribió, con las variables
  `{path}`, `{branch}`, `{file}`, `{line}` sustituidas, y nunca desde el
  `.meltemi/` de un proyecto.
- **Enmienda de rumbo**: `rumbo/product.md`, «Qué NO es», gana «ni una
  terminal integrada: la terminal es la del usuario, y Meltemi la abre donde
  hace falta»; `edit-surface` lo recoge como postura. **Gate**: la
  ratificación del mantenedor; hasta entonces, las plantillas se implementan
  y la enmienda queda aplicada y marcada pendiente, como las anteriores.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `edit-surface`: + requisito «Plantillas de apertura hacia herramientas del
  usuario» (PR y terminal; ámbito usuario; variables; nunca desde el
  proyecto) y la postura sobre terminales.
- `gui-shell` y `tui-shell`: + las dos acciones.

## Impact

- Archivos: `desktop/src/fsops.rs`, `desktop/ui/src/lib/{ui-state.ts,
  views/Settings.svelte, views/Review.svelte, views/SessionDetail.svelte}`,
  `tui/src/shell/`, `.meltemi/rumbo/product.md` (enmienda), `meltemi.md`
  (§1, no-objetivos), `docs/`.
- Cero dependencias nuevas; cero RPC.
- Riesgo: una plantilla que ejecuta algo inesperado. Solo ámbito usuario, se
  muestra el comando antes de ejecutarlo la primera vez, y nunca se hereda
  de un repositorio.

## Fuera de alcance

- Un cliente de GitHub, Linear o de CI dentro de Meltemi: rumbo y §3.
- Una terminal embebida, con o sin WebGL: no-objetivo, ahora por escrito.
- Que un agente abra PRs por su cuenta: es su herramienta y su permiso, por
  el proxy, como cualquier comando.

<!-- meltemi:context:end -->
