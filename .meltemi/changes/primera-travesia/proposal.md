# primera-travesia

> Vía completa (proposal → design → specs → tasks): una change paraguas, como
> `entrega-sin-huecos`, que inventaría lo que falta entre «hay una release
> publicada» y «el mantenedor trabaja a diario con Meltemi: su Mac como
> anfitrión de todos sus agentes y su teléfono como puesto de mando», y ordena
> las changes que lo cierran. Nace del pedido del mantenedor del 2026-11-23.
>
> **Estado al 2026-12-18.** El texto es el inventario del 23 de noviembre sobre
> v0.2.30 y se conserva como se escribió. Desde entonces se resolvió una parte:
> el gate `deny` y el PR #9 están en `main`; el teléfono es Android (D2) y su APK
> firmado viaja en cada release; el compañero lee la actividad y el diff, y se
> vincula por QR en la red local; y la enmienda de `continuidad-entre-dispositivos`
> admite un relé optativo, lo que cambia D6. Siguen sin tomarse D1, D3, D4, D5, D7,
> D8 y D9, y nada se ha probado en un Mac real. Cualquier change que salga de aquí
> debe volver a comprobar su brecha.

> **Borrador.** Las decisiones de abajo son del mantenedor y están sin tomar.
> Cuatro de ellas son enmiendas a specs de gobernanza que hoy prohíben lo que
> se pide; nada de esta tanda se implementa antes de que las firme.

## Decisiones del mantenedor (pendientes, 2026-11-23)

Cada una trae la recomendación de quien hizo el inventario.

- **D1. Qué es «la primera versión».** Recomendación: tres hitos, cada uno
  usable. **0.3.0 «el Mac anfitrión»**: el hub funciona a diario en el Mac y
  el teléfono aprueba y dirige. **0.4.0 «el puesto de mando»**: se encarga
  trabajo y se leen resultados desde el teléfono, con aviso y varias máquinas.
  **0.5.0 «manos en la máquina»**: capturas de pantalla y aplicaciones. El
  motor BYOK va en paralelo y no es gate de ninguno.
- **D2. El teléfono es Android o iPhone.** El compañero es Android y iOS está
  escrito como fuera de alcance (`apk-en-la-release`). Si es iPhone, la tanda
  2 gana `companero-ios` y pasa a depender del Apple Developer Program.
- **D3. Enmienda: el compañero encarga.** `mobile-companion` limita «dirigir»
  a sesiones existentes y exige enmienda fundacional para ampliar. Se propone
  un quinto verbo, **encargar**: abrir una sesión nueva eligiendo máquina,
  carpeta, agente, modelo e instrucción. Sigue sin autoría de código ni specs.
- **D4. Enmienda: quién avisa cuando no hay nadie.** Hoy el aviso de espera lo
  emite un cliente conectado, nunca el daemon, y una petición sin cliente se
  deniega a los 30 s. Se propone que el daemon ejecute el comando de aviso
  **del usuario** cuando no hay cliente, y que una sesión encargada a
  distancia espere la decisión en vez de denegarla. El daemon sigue sin abrir
  red: lanza un comando, como lanza a un agente.
- **D5. Enmienda: la bandeja de varias máquinas.** `remote-access` dice que
  ninguna superficie agrega sesiones de más de una máquina. Se propone admitir
  una sola vista agregada, «lo que espera decisión», compuesta en el cliente
  con un canal SSH por máquina. Ningún daemon se entera de los otros.
- **D6. Llegar desde fuera de casa, sin relé.** El rumbo dice «ni un servicio
  en la nube» y la spec rechaza todo relé. Recomendación: mantenerlo. La
  salida es la VPN del propio usuario (Tailscale, WireGuard), con receta
  verificada y un diagnóstico que diga qué falta.
- **D7. Por dónde se controla la máquina.** Recomendación: por las
  herramientas del agente a través del proxy (`open -a`, `screencapture`) y
  por servidores MCP que el usuario configure; nunca herramientas propias de
  Meltemi ni un cliente MCP en el daemon, que ya están escritos como «no».
  Con una regla nueva: el control del escritorio escala siempre, también en
  modo autónomo (§3).
- **D8. Trabajo desatendido fuera de un repositorio.** Una sesión libre en
  `~/Documents` corre sobre la raíz, sin worktree ni punto de restauración,
  porque el design asumía «el humano está en el compositor». §3 dice que los
  agentes operan en worktrees aislados. Hace falta la postura por escrito.
- **D9. BYOK mientras no hay motor propio.** `motor-propio-byok` es solo una
  propuesta. Recomendación: declarar la vía interina (OpenCode con las claves
  del usuario, por perfil) y verificarla contra un modelo real.

## Why

El mantenedor quiere usar Meltemi ya: en su Mac, con Claude Code, Codex,
OpenCode y acceso por clave de API en un solo lugar, y dirigido desde el
teléfono, incluida la máquina misma. Revisado contra `origin/main` (d741898),
la rama `companero-que-conecta` (PR #9) y la release v0.2.30:

- **La release automática existe, y hoy no publicaría.** Cada push a `main`
  con CI verde publica (v0.2.27 a v0.2.30 salieron así). Pero
  `cargo deny check advisories` falla al menos desde el 2026-11-17 y el
  2026-11-23 da cuatro errores en `main`: RUSTSEC-2026-0495 (`russh` 0.63.3,
  se arregla en 0.65.0; el PR #9 ya lleva 0.65.1), RUSTSEC-2026-0594
  (`cookie` 0.18.1, se arregla en 0.18.3), RUSTSEC-2026-0592 (`url` 2.5.8,
  se arregla en 2.5.9) y RUSTSEC-2026-0543 (`chrono` sin mantenimiento, sin
  actualización posible; llega por `russh-util` solo para `wasm32`, que
  ningún build del proyecto compila). `deny` es gate de CI y de la release.
  El PR #10 los resolvió el mismo día y publicó v0.2.31.
- **El hub de harnesses es real para tres agentes, y solo se probó en
  Windows.** Claude Code y Codex (nivel 2, adaptadores propios que viajan en
  el archivo del núcleo) y OpenCode (nivel 1) corrieron de punta a punta con
  permisos, perfiles, modelo y cola de instrucciones. Gemini CLI y otros
  cuatro están en el catálogo sin haberse ejecutado nunca. Ningún informe de
  `docs/qa/` es de un Mac: `scripts/smoke-agents.sh` no se ha corrido.
- **En macOS la app de escritorio probablemente no encuentra el daemon.**
  `desktop/tauri.conf.json` no declara `externalBin`: el DMG no trae
  `meltemid` ni los adaptadores. `bootstrap.rs` busca el daemon junto al
  ejecutable y luego en `PATH`, y nada captura el `PATH` del shell de login,
  que una app abierta desde Finder no hereda. Tampoco hay rutas de Homebrew en
  el registro de flota. Además el DMG no está firmado ni notarizado
  (`firma-de-plataforma`, 0/13).
- **El anfitrión no se sostiene solo.** No hay servicio de arranque (ni
  LaunchAgent ni comando `service`): tras reiniciar, alguien tiene que correr
  un comando `meltemi` en la máquina, y `meltemi bridge` rehúsa arrancar el
  daemon. No hay nada que mantenga la máquina despierta; ni código, ni change,
  ni entrada en el backlog.
- **El teléfono llega, pero no alcanza para mandar.** En `main` el compañero
  no conecta; en la rama del PR #9 empareja con su propia clave SSH, lista las
  sesiones vivas, aprueba y dirige, probado en emulador contra `mock-sshd`. No
  abre sesiones (la spec lo prohíbe), no muestra el transcript ni el diff,
  guarda un solo destino, y al pasar a segundo plano suelta el canal: si no
  queda otro cliente, lo pendiente se deniega a los 30 s y la sesión ociosa
  termina. El APK no se compila ni se firma en CI (`apk-en-la-release`, 0/10).
- **La máquina no se controla ni se ve.** No hay captura de pantalla ni
  lanzamiento de aplicaciones; hoy solo cabe por el shell del agente, una
  aprobación por comando. El contrato no tiene tipo de imagen y los
  adaptadores son de solo texto, así que una captura no llegaría al
  transcript. Los servidores MCP solo alcanzan a agentes que anuncian http o
  sse (`mcp-stdio-passthrough`, propuesta).
- **BYOK no existe.** `motor-propio-byok` tiene solo `proposal.md`. El
  adaptador de Claude rehúsa a propósito un CLI que corre con clave de API
  (`provider_surface_not_signed_in`). La única vía hoy es OpenCode con sus
  propios proveedores, y esa receta se verificó «en forma», no contra un
  modelo.

Lo que sí está: sesiones que sobreviven al cierre de la GUI, el proxy de
permisos, la lista de máquinas en escritorio y TUI, sesiones libres sobre
cualquier carpeta, y un daemon que nunca abre un puerto. La distancia es de
entrega y de alcance del compañero, no de núcleo.

## What Changes

- **Inventario de brechas**, con su dueño: la tabla de abajo, mantenida en
  `docs/plan-de-cambios.md` como la tanda de esta paraguas.
- **Tanda 0, desbloquear el camino** (vía rápida, antes que nada):
  el gate ya está verde (PR #10, v0.2.31, 2026-11-23) y el PR #9 está al
  día con `main` y con CI verde; falta su merge.
- **Tanda 1, «el Mac anfitrión» (0.3.0)**:
  - `mac-de-primera-mano` (nueva): la app encuentra el daemon, los adaptadores
    y los agentes cuando se abre desde Finder; `meltemi bridge` se resuelve por
    SSH no interactivo; rutas de Homebrew en el registro; `smoke-agents.sh` y
    `docs/prueba-de-uno.md` corridos en un Mac real, con informe.
  - `anfitrion-siempre-listo` (nueva): `meltemi service install|uninstall|status`
    (LaunchAgent, unidad systemd de usuario, tarea de Windows) y mantener la
    máquina despierta mientras haya sesiones activas, visible y conmutable en
    TUI y GUI (§4), en las tres plataformas (§7). `doctor` diagnostica lo que
    Meltemi no puede cambiar, como el reposo por tapa cerrada.
  - `firma-de-plataforma` (existente), con la pierna de macOS primero.
  - `release-para-un-desarrollador` 5.1 y 5.2: la prueba de uno, y la 0.3.0.
- **Tanda 2, «el puesto de mando» (0.4.0)**:
  - `apk-en-la-release` (existente) y la firma del APK; pierna en un teléfono
    real.
  - `companero-que-lee` (nueva): transcript y diff en el teléfono. Cabe en
    «monitorear» y «revisar»; no necesita enmienda.
  - `companero-que-encarga` (nueva, D3): abrir una sesión desde el teléfono.
  - `espera-que-avisa` (nueva, D4): la espera sin cliente y el aviso que lanza
    el daemon.
  - `maquinas-en-el-telefono` (nueva, D5): varias máquinas en el compañero y
    la bandeja agregada, también en escritorio y TUI (§4).
  - `camino-desde-fuera` (nueva, D6): la receta con la VPN del usuario, el
    emparejamiento por QR y el diagnóstico.
- **Tanda 3, «manos en la máquina» (0.5.0)**:
  - `imagenes-en-el-transcript` (nueva): un tipo aditivo de imagen en el
    contrato, su mapeo en los adaptadores y su render en GUI, TUI y teléfono.
  - `control-del-anfitrion` (nueva, D7 y D8): la regla de permisos del control
    del escritorio, la postura del trabajo desatendido fuera de un
    repositorio, y la receta con sus límites por plataforma.
  - `mcp-stdio-passthrough`, `codex-reanudar-y-mcp` y
    `adjuntos-en-el-compositor` (existentes).
- **En paralelo, «el hub completo»**: `motor-propio-byok`,
  `extension-acp-usage`, `selector-de-modelo-que-sabe`, `comandos-del-agente`,
  `herramientas-a-la-vista` y `flota-ampliada` (existentes), más la corrida
  real de Gemini CLI y del overlay de permisos de OpenCode.

### Las brechas

| Brecha | Hoy | La cierra |
| --- | --- | --- |
| El gate `deny` | rojo: tres avisos | tanda 0 |
| El compañero conecta | solo en la rama del PR #9 | merge del PR #9 |
| Un Mac real | nunca probado; la app no trae ni encuentra el daemon | `mac-de-primera-mano` |
| El aviso de Gatekeeper | DMG sin firma ni notarización | `firma-de-plataforma` |
| Arranque del daemon | a mano tras cada reinicio | `anfitrion-siempre-listo` |
| La máquina despierta | nada | `anfitrion-siempre-listo` |
| El APK | sin build ni firma en CI; solo emulador | `apk-en-la-release`, `firma-de-plataforma` |
| Leer resultados en el teléfono | sin transcript ni diff | `companero-que-lee` |
| Encargar desde el teléfono | prohibido por spec | D3, `companero-que-encarga` |
| El teléfono como único cliente | deniega a los 30 s; sin aviso | D4, `espera-que-avisa` |
| Varias máquinas en el teléfono | un destino; agregación prohibida | D5, `maquinas-en-el-telefono` |
| Desde fuera de casa | VPN del usuario, sin receta verificada | D6, `camino-desde-fuera` |
| iPhone | no existe | D2, `companero-ios` si aplica |
| Capturas y aplicaciones | solo por el shell del agente; la imagen no vuelve | `imagenes-en-el-transcript`, `control-del-anfitrion` |
| MCP para todos los agentes | solo http o sse | `mcp-stdio-passthrough`, `codex-reanudar-y-mcp` |
| Clave de API propia | sin motor; Claude por clave se rehúsa | D9; `motor-propio-byok` |
| Codex | sin reanudar ni MCP; rehúsa 1.0.0 en adelante | `codex-reanudar-y-mcp` |
| Uso y coste | solo OpenCode | `extension-acp-usage` |
| Sesiones libres en paralelo | comparten la raíz | por abrir, tras D8 |
| Actualizar Meltemi | volver a la página de releases | `distribucion-y-actualizacion` |

### El orden

| Orden | Change | Hito | Depende de |
| --- | --- | --- | --- |
| 0º | gate `deny` y merge del PR #9 | — | la decisión sobre `chrono` |
| 1º | `mac-de-primera-mano` | 0.3.0 | un Mac del mantenedor |
| 2º | `anfitrion-siempre-listo` | 0.3.0 | — |
| 3º | `firma-de-plataforma` (macOS) | 0.3.0 | Apple Developer Program |
| 4º | `release-para-un-desarrollador` 5.x | 0.3.0 | 1º a 3º |
| 5º | `apk-en-la-release` y firma del APK | 0.4.0 | D2, la clave del APK |
| 6º | `companero-que-lee` | 0.4.0 | PR #9 |
| 7º | `espera-que-avisa` | 0.4.0 | D4 |
| 8º | `companero-que-encarga` | 0.4.0 | D3, 7º |
| 9º | `camino-desde-fuera` | 0.4.0 | D6 |
| 10º | `maquinas-en-el-telefono` | 0.4.0 | D5 |
| 11º | `imagenes-en-el-transcript` | 0.5.0 | — |
| 12º | `mcp-stdio-passthrough`, `codex-reanudar-y-mcp` | 0.5.0 | — |
| 13º | `control-del-anfitrion` | 0.5.0 | D7, D8, 11º |
| paralelo | `motor-propio-byok` y el resto del hub | — | D9 |

## Capabilities

### New Capabilities

- Ninguna en esta paraguas: cada capacidad nueva o modificada la declara su
  change.

### Modified Capabilities

- `mobile-companion`: enmienda del alcance (D3) cuando el mantenedor la firme.
- `remote-access`: enmiendas del aviso (D4) y de la agregación (D5), ídem.

## Impact

- Archivos de esta paraguas: este directorio y `docs/plan-de-cambios.md`.
  **No toca código de producto ni workflows**: cada cosa que los toca tiene su
  change.
- Cero dependencias nuevas en esta paraguas. Mantener la máquina despierta y
  el servicio de arranque se pueden hacer con las API del sistema; lo que
  traiga cada change se justifica en su design (§10).
- Lo que solo el mantenedor puede hacer: tomar D1 a D9 y firmar las
  enmiendas; decir qué Mac y qué teléfono tiene; contratar el Apple Developer
  Program y generar la clave del APK; activar el inicio de sesión remoto en el
  Mac y su VPN; correr la prueba de uno en el Mac.
- Riesgo: que el alcance del compañero crezca hasta ser otra superficie de
  autoría, o que el trabajo desatendido haga algo que nadie miró. Por eso
  encargar no es redactar, el control del escritorio escala siempre, y cada
  ampliación entra por enmienda firmada y no por implementación.
- Por verificar en un Mac real antes de escribir el design de
  `control-del-anfitrion`: qué permisos de macOS pide la captura de pantalla
  al proceso que la lanza, y qué se obtiene con la tapa cerrada y sin pantalla
  externa.

## Fuera de alcance

- Un relé o cualquier servicio en la nube de Meltemi: rumbo y §3.
- Herramientas de control del escritorio propias de Meltemi, o un cliente MCP
  en el daemon: ya escritos como «no».
- Tareas programadas o recurrentes: no hay nada, y el rumbo dice «ni CI/CD»;
  entra como propuesta propia si el uso lo pide.
- App stores (Play, App Store): el APK sale en la release.
- Autoría de código o de specs en el teléfono.
