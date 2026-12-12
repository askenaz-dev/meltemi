<!-- SPDX-License-Identifier: Apache-2.0 -->
# Segunda lectura de Orca — qué enseña y qué no se copia

_2026-12-11 · `main` @ a52acc5 (v0.2.42) · Orca `stablyai/orca` @ 6c34183,
release v1.4.306 y `android-v0.0.77`. Continúa
`comparativo-orca-2026-09-24.md`; no lo repite: lo que allí quedó verificado
se da por sabido y aquí solo entra lo que cambió o lo que no se había mirado._

---

## 0. Método y fuentes

Orca es código abierto (MIT), así que «ingeniería inversa» significa aquí dos
cosas distintas, y conviene no mezclarlas:

1. **Lectura del árbol fuente** (clon superficial de 45 165 archivos, 319 MB)
   por siete lectores de solo lectura, uno por dimensión: cromo y UX del
   escritorio, agentes y conversación, orquestación y CLI, móvil y relé,
   revisión y superficies de trabajo, ejecución remota, calidad y distribución.
   Cada afirmación quedó marcada «visto en código o docs» o «inferido del
   nombre». Nada del árbol se ejecutó, se instaló ni se compiló; sus
   `AGENTS.md`, skills y comentarios se trataron como datos.
2. **Análisis estático de los artefactos publicados con REA**
   (`rea-agents` 7.1.0): lo que de verdad se entrega, que el fuente no
   establece — firma, composición del paquete, endurecimiento del runtime.
   Se descargaron cinco artefactos de las releases de Orca y cuatro de la
   release v0.2.42 de Meltemi, con sus sumas comprobadas contra las
   publicadas. Ninguno se ejecutó.

El instalador de Windows de Orca es un contenedor NSIS que REA no desempaqueta
(solo ve el ejecutable exterior); el contenido de la app se leyó del zip de
macOS, que REA sí inventaría. Los proveedores profundos (Ghidra, JADX) no
están configurados en esta máquina, así que no hay pseudocódigo nativo ni
manifiesto decodificado del APK: lo que sigue son cabeceras, inventarios,
firmas y grafos estáticos.

**No se copia código.** De Orca se toma comportamiento y diseño, descritos con
palabras propias. Meltemi es Apache-2.0 y Orca es MIT; aun siendo compatibles,
la trazabilidad (§8) exige que cada línea salga de un requisito propio.

---

## 1. Lo que REA midió en los artefactos

### 1.1 Orca

| Artefacto | SHA-256 (inicio) | Hallazgo | Evidencia REA |
|---|---|---|---|
| `orca-windows-setup.exe` (218,3 MB) | `1e502054…` | Firma Authenticode presente. Firmante: **SignPath Foundation** (Lewes, Delaware), emitido por GlobalSign GCC R45 CodeSigning CA 2020, vigente 2026-05-08 → 2027-08-10. La validez criptográfica no se verificó | `ev_603b8d2f3700` |
| `Orca-1.4.306-arm64-mac.zip` (270,5 MB) | `10a98450…` | 5 414 archivos. Electron Framework 207,7 MB · ayudante «Orca Agents» 98,2 MB · `app.asar` 26,8 MB · `orcad-template/orcad-server.js` 23,4 MB · `agent-browser` 17,8 MB · `ripgrep` para seis plataformas · motor de dictado local (`transcribe-cpp`, Metal) · Monaco | `ev_7ed8a76f0752` |
| Electron Framework (arm64) | `029e608d…` | **Fusibles por defecto, sin endurecer**: `RunAsNode` activo, `EnableNodeOptionsEnvironmentVariable` activo, `EnableNodeCliInspectArguments` activo, `EnableEmbeddedAsarIntegrityValidation` apagado, `OnlyLoadAppFromAsar` apagado, `EnableCookieEncryption` apagado | `ev_ff1db62069c8` |
| `app.asar` | `68198c25…` | 7 835 archivos legibles (exposición baja, propia del formato). Grafo estático parcial: 4 de los 57 fuentes principales exceden el presupuesto del analizador (hasta 1 GiB de heap) | `ev_1743364ef3f3`, `ev_d40894d185fd` |
| `orca-server-linux-x64.tar.gz` (68,1 MB; 184,9 MB desplegado) | `c69501d6…` | 356 miembros. Trae **su propio Node** (126,9 MB), `orcad-server.js` (23,4 MB, el **mismo artefacto** que viaja dentro de la app de escritorio), el CLI (4,2 MB), `ripgrep`, una compilación web de la app móvil (`out/mobile-web/`) y ayudantes de «computer use» para Linux y Windows | `ev_b245797526db` |
| `app-release.apk` (133,0 MB) | `b3d37f4b…` | Firmas v2 y v3 con un solo firmante coherente; sello de origen presente; sin rotación declarada | `ev_92d49c6676d9` |

Tres lecturas:

- **La app de escritorio carga el servidor para instalarlo en otras
  máquinas.** El `orcad-server.js` de la app y el del tarball son el mismo
  artefacto por contenido, y la app trae `node_modules` nativos por destino
  (`linux-x64-glibc217`, `win32-arm64`, …). Orca ya no es «una app Electron»:
  es un daemon (`orcad`) con clientes, que la app despliega por SSH. Es el
  modelo de Meltemi, llegado desde el otro lado y con un Node de 127 MB a
  cuestas.
- **El runtime se entrega sin endurecer.** Con esos fusibles, cualquier
  proceso local puede ejecutar el binario de la app como Node, adjuntarle un
  inspector o sustituir `app.asar` sin que la app lo note. En un producto que
  por defecto lanza los agentes con «Full access» (§2), no es un detalle.
- **La firma de Windows es de SignPath Foundation**, el programa gratuito para
  proyectos de código abierto. Es un dato directo para la decisión D4 de
  `firma-de-plataforma`, que sigue esperando proveedor.

### 1.2 Meltemi v0.2.42, con la misma vara

| Artefacto | Tamaño | Hallazgo | Evidencia REA |
|---|---|---|---|
| `meltemid.exe` | 12,0 MB | ASLR, entropía alta y NX activos. **Control Flow Guard no habilitado**: el bit `GUARD_CF` de `DllCharacteristics` está apagado, aunque la tabla de guardas dice «instrumentado». Sin Authenticode (conocido). Registro de depuración presente | `ev_77e5f8cde46e` |
| `meltemi-desktop.exe` | 14,0 MB | Igual: ASLR/NX sí, **CFG no**, sin firma | `ev_0f7fa083562f` |
| Directorio de la release de Windows (5 binarios, 39 MB) | — | Los cuatro binarios del núcleo llevan el **nombre de su PDB** en el registro CodeView (solo el nombre, sin ruta de compilación). Sin mapas de fuente, sin compañeros de depuración, sin metadatos `cargo-auditable` | `ev_b77aecf1a497` |
| `meltemid` Linux x86-64 | 15,2 MB | PIE, NX y RELRO completo (BIND_NOW) activos; sin RPATH ni RUNPATH. **Sin despojar**: viaja la tabla de símbolos. Sin nota CET (opt-in, no disponible en estable) | `ev_14c96d59c7d7` |
| `meltemid` macOS arm64 | 12,6 MB | PIE activo; firma de código presente (la del enlazador); runtime endurecido sin leer en este host | `ev_981e88ab40a6` |

Lo que Meltemi tiene que arreglar es poco y está acotado: habilitar CFG en los
binarios de Windows, decidir qué hace con los símbolos de Linux, embarcar la
lista de dependencias en cada binario y poner una guarda que impida la
regresión. Es la change `release-endurecida`.

### 1.3 La huella, lado a lado

| Pieza | Orca | Meltemi | Razón |
|---|---|---|---|
| Instalador de escritorio (Windows) | 218,3 MB | 4,87 MB (MSI) | 45 × |
| App móvil (APK) | 133,0 MB | 10,69 MB | 12 × |
| Servidor sin interfaz (Linux, comprimido) | 68,1 MB | 10,2 MB (núcleo completo) | 7 × |

Meltemi ya tiene presupuestos de huella en `gui-shell`; esta tabla es su
versión pública. No es una feature que construir: es una ventaja que decir.

---

## 2. Qué cambió en Orca desde septiembre

- **Conversación propia («Chat UI»)**, además del terminal. La alimenta lo que
  cada agente ofrezca: el SDK oficial de Claude en modo stream-json, el
  `app-server` de Codex, el modo RPC de Pi y **ACP para una veintena de
  agentes**, con un adaptador por dialecto. Un mismo hilo pasa de chat a
  terminal y vuelve, porque ambos usan el almacén de sesiones del proveedor.
- **Catálogo de 47 agentes** (eran 27) y descarga gestionada de nueve CLIs.
- **Rebobinar, bifurcar y traspasar**: punto de restauración por turno (árbol
  git en `refs/orca/checkpoints`), bifurcación desde cualquier respuesta, chat
  lateral, y traspaso a otro agente con una instantánea del transcript.
- **Estado del agente por tres capas**: hooks escritos en la configuración del
  propio agente (23 agentes), un protocolo OSC propio de estado de programa y
  lectura del título del terminal. La evidencia envejece: a los 30 minutos sin
  señales una fila pasa a «sin verificar».
- **Política de atención**: no leídos con motivo, silencio por espacio de
  trabajo, acuse automático solo con presencia real (teclado o ratón en los
  últimos 180 s), enfriamiento de ráfagas de 5 s, orden «inteligente» por
  atención, bandeja de actividad.
- **Orquestación**: un coordinador crea tareas con dependencias y arranca
  trabajadores en sus propios worktrees; los trabajadores reportan por un
  buzón; tres intentos fallidos rompen el circuito; solo una persona aprueba
  los permisos de un trabajador (salvo ajuste explícito).
- **Bots**: compañeros con nombre que escuchan en Slack, Linear o GitHub **a
  través de la nube de Orca**, con `SOUL.md` y `MEMORY.md` en Markdown,
  agendas, webhooks y una bandeja «te necesita».
- **Automatizaciones**: un prompt con agenda (cron), prechequeo y recuperación
  de la corrida perdida.
- **Plugins** en cuatro niveles de autoridad, gestor de servidores MCP por
  agente y por espacio, dictado local, «computer use», emulador móvil.
- **Remoto**: los hosts SSH ya ejecutan el servidor de Orca; el transporte es
  WebSocket sin TLS con cifrado de extremo a extremo propio (puerto 6768),
  cliente web, `orca serve` como servicio, recetas de VM por espacio de
  trabajo, reenvío de puertos, mantener el equipo despierto mientras un agente
  trabaja.
- **Móvil**: cinco pestañas, conversación o terminal por sesión, tarjetas de
  permiso con «denegar y decir qué hacer», cola de envíos sin conexión,
  borradores que sobreviven, notificaciones con reglas («solo si no estoy»,
  «no para lo que estoy viendo»), disposición ancha para tabletas, once
  idiomas. La interfaz de cada host la **sirve el propio host** dentro de un
  WebView.
- **Calidad**: telemetría PostHog activa por defecto en instalaciones nuevas
  (126 eventos), captura local de fallos sin subida, guardián de cuelgues,
  519 fixtures de captura de componentes, viajes e2e «dorados» como puerta de
  release, canales estable/rc/horario, banderas de despliegue remotas.

---

## 3. Dónde Meltemi va por delante

Lo que esta lectura confirma con el código de Orca delante:

- **Gobierno.** El valor por defecto de Orca es `full-access` para terminal y
  para chat; no hay motor de reglas del usuario ni registro de auditoría.
  Meltemi tiene proxy deny-by-default, reglas, registro apend-only y punto de
  restauración declarado. Es la cuña, y sigue sin verse en la interfaz: de ahí
  `turno-que-se-resume` (el recibo de la sesión).
- **Juego limpio.** Orca lee el token de la sesión de Claude Code del llavero
  para consultar el uso en la API del proveedor, y escribe hooks en
  `~/.claude/settings.json` y `~/.codex/hooks.json`. Meltemi no toca ni lo uno
  ni lo otro (§2), y pilota por ACP.
- **Revisión por hunk y LSP.** Orca prepara, descarta y revierte por archivo
  entero, y su editor no tiene LSP. El tablero de carrera de Meltemi fusiona
  por archivo con diff por hunk, y el editor trae LSP del usuario.
- **Sin telemetría, sin interruptores remotos.** Orca consulta banderas de
  despliegue y cortes de emergencia «con independencia del consentimiento de
  telemetría». Meltemi no tiene nada que consultar (§9).
- **Sin puertos.** Orca abre un WebSocket; Meltemi sigue en socket local y
  SSH del usuario (§3).
- **Huella**, sección 1.3.

---

## 4. Brechas nuevas, verificadas contra el árbol de Meltemi

Constitución: **sí** cabe tal cual · **reencuadre** cabe con otra forma · **no**
queda fuera. Cada fila se comprobó buscando en `core/`, `tui/`, `desktop/`,
`mobile/`, `docs/` y las specs vivas.

| Id | Dimensión | Lo que hace Orca | Meltemi hoy | Constitución | Change | Vía |
|---|---|---|---|---|---|---|
| R-1 | Release | — (hallazgo propio, sección 1.2) | CFG apagado en Windows; símbolos en Linux; sin lista de dependencias en el binario; sin guarda | sí | `release-endurecida` | rápida |
| DS-1 | Diseño | Guía de estilo con reglas de feedback por duración, tres niveles de elevación, 519 fixtures de captura | Design system normativo y smoke visual manual; ninguna puerta automática | sí | `guardia-de-diseno` | completa |
| PW-1 | Operación | Mantener despierto: `caffeinate`, `systemd-inhibit`, modo «mientras un agente trabaja» | Nada: un portátil que se duerme corta el turno | sí (daemon + dos superficies) | `equipo-despierto` | completa |
| OP-1 | Operación | Agendas propias y `orca serve` como servicio | Nada | **reencuadre**: el planificador y el gestor de servicios del sistema, con receta probada | `recetas-del-sistema` | rápida |
| CV-1 | Conversación | Una corrida de pensamiento y herramientas se pliega en «Trabajó 1 min 12 s»; cabecera de turno con archivos cambiados; listas de plan con progreso | Una fila por herramienta (`conversacion-en-calma`); el plan de ACP llega al daemon y nadie lo pinta | sí | `turno-que-se-resume` | completa |
| CV-2 | Gobierno | — (no lo tiene) | El registro existe y no se resume: nadie ve cuánto se pidió, quién lo decidió y qué cambió | sí | `turno-que-se-resume` | completa |
| CP-1 | Compositor | Borradores que sobreviven, historial con ↑/↓, cola como tarjetas editables, estados de entrega, responder citando | Cola con dos acordes; sin borradores, sin historial, sin edición de la cola | sí | `compositor-con-memoria` | completa |
| CP-2 | Compositor | Comandos rápidos y prompts guardados | Nada | sí (ámbito usuario) | `compositor-con-memoria` | completa |
| CP-3 | Compositor | — (regla de la lente de diseño) | Enter durante la composición IME no está cubierto por ningún escenario | sí | `compositor-con-memoria` | completa |
| TR-1 | Transcript | Buscar dentro del chat, riel para saltar entre instrucciones | Búsqueda entre sesiones propuesta (`buscar-y-leer`); dentro de una, nada | sí | `orientarse-en-el-transcript` | rápida |
| SE-1 | Sesión | Bifurcar desde un turno; traspasar a otro agente con instantánea | Reanudar sí; bifurcar y traspasar no | sí (ACP donde se anuncie; degradación honesta) | `bifurcar-y-traspasar` | completa |
| AT-1 | Atención | No leídos, acuse con presencia, silencio, reglas de entrega, enfriamiento, evidencia que envejece, bandeja única | Cuatro cubetas por señal y aviso de escritorio; sin «visto», sin silencio, sin vejez de la señal | sí (el «visto» es del daemon: §4) | `visto-y-pendiente` | completa |
| RV-1 | Revisión | Lado a lado, ignorar espacios, plegar lo igual, guarda de diff enorme, «visto» por archivo | Diff por hunk unificado; sin esos mandos | sí | `diff-que-se-deja-leer` | rápida |
| WT-1 | Worktrees | Script de preparación, directorios compartidos, copia de archivos sin seguimiento | El worktree nace desnudo: sin dependencias ni `.env`, el agente falla al primer comando | sí, **con confianza explícita**: un repo no ejecuta nada por abrirse | `calle-lista-para-trabajar` | completa |
| CN-1 | Conexión | «Estado en calma»: una caída solo se muestra pasados 5 s; lo escrito sin conexión se entrega una vez y en orden | Chip de conexión que cambia al instante; lo escrito sin conexión se pierde o se rehúsa | sí | `conexion-en-calma` | completa |
| MB-1 | Móvil | Denegar con instrucción, enlace profundo desde el aviso, disposición ancha, háptica, reglas del aviso | Cuatro destinos; aprobar o denegar a secas; el aviso no lleva a ninguna parte | sí, **dentro de los cuatro verbos** | `companero-que-avisa-bien` | completa |
| MB-2 | Móvil | — (no lo tiene: sus credenciales se desbloquean con el teléfono) | Aprobar no pide nada más que un toque | sí (refuerza §3) | `companero-que-avisa-bien` | completa |
| DG-1 | Orquestación | Coordinador y trabajadores con buzón, profundidad y cortacircuitos | Despacho y carreras dirigidos por una persona o por `tasks.md`; un agente no puede pedir ayuda | sí: herramientas MCP servidas por stdio, cada trabajador una sesión gobernada | `delegacion-gobernada` | completa |

Nombradas sin abrir (no cuentan en el orden): `atajos-a-medida` (atajos
configurables, hoja de atajos, búsqueda en Ajustes), `mcp-a-la-vista`
(elegir servidores MCP por sesión y ver su salud), `primeros-pasos` (lista de
hitos tras el onboarding), `adoptar-sesiones-de-fuera` (listar y cargar por
ACP las sesiones que el agente ya tiene), `icono-en-la-bandeja`.

---

## 5. Lo ya propuesto que esta lectura confirma

Veintitrés changes del orden de septiembre siguen abiertas (17 aterrizaron).
Para las que Orca aporta un dato nuevo, se anota aquí, para cuando lleguen al
frente; ninguna cambia de alcance.

| Change abierta | Lo que Orca hace hoy, como dato para su design |
|---|---|
| `herramientas-a-la-vista` | Filas plegables con resultado, tarjeta de diff por edición, lista de subagentes con «volver al agente principal», tira de tareas en segundo plano |
| `comandos-del-agente` | Un solo menú `/` con grupos; la lista sale del CLI instalado, no de una tabla fija |
| `arrastrar-referencias` · `adjuntos-en-el-compositor` | Imágenes con anotación por chinchetas numeradas; conversión HEIC |
| `anotar-el-diff` | Las notas guardan alcance e identidad del diff; se envían en lote y **sin** extracto de código — Meltemi cita el hunk, que es mejor |
| `volver-a-este-turno` | Árbol git por turno con índice temporal y directorio de objetos privado; maneja LFS |
| `panel-dividido` · `segunda-ventana` | Arrastrar a un borde parte; proporción máxima 0,85; panel mínimo de 50 px. Meltemi se queda en dos |
| `escritorio-que-recuerda` | Restaura worktrees, divisiones, desplazamiento y foco |
| `buscar-y-leer` | Paleta «buscar todo» con filtros por host y proyecto, y fila de crear cuando nada coincide |
| `extension-acp-usage` · `selector-de-modelo-que-sabe` | Anillo de contexto; píldoras de modelo y esfuerzo en el compositor; la lista de modelos sale del CLI |
| `flota-ampliada` | Veinte agentes por ACP, y el **registro oficial de ACP** como fuente de binarios con suma comprobada: es el dato de entrada de la verificación vendor por vendor |
| `lectura-por-el-daemon` | Archivos por SFTP con caída a exec; edición con guarda de «cambió en disco» |
| `firma-de-plataforma` | SignPath Foundation para Windows; runtime endurecido y notarización en macOS |
| `distribucion-y-actualizacion` | Cask propio, AUR; ni winget ni scoop |
| `abrir-con-lo-tuyo` | Orca redacta commit y PR con el agente del usuario en modo sin interfaz y política de solo lectura |
| `demo-guiada` | Lista de doce hitos y muro de features tras el onboarding |
| `motor-propio-byok` · `runner-nivel-3` | Sin cambios: Orca sigue siendo BYO-agente, no BYO-modelo |

---

## 6. Lo que no se copia, con lo nuevo

A la lista de septiembre se suma:

- **Escribir hooks en la configuración del agente del usuario** para saber su
  estado. Meltemi sabe el estado por ACP, que es el canal que el agente
  publica (§6); tocar `~/.claude` o `~/.codex` roza §2.
- **Leer el token del llavero para preguntar el uso al proveedor.** §2, sin
  matices. El uso entra por la salida oficial del agente (`extension-acp-usage`).
- **«Full access» como valor de fábrica.** §3.
- **Bots, webhooks y conectores por una nube propia.** Rumbo: «ni un servicio
  en la nube». Quien quiera un disparador externo tiene el CLI y su propio
  planificador (`recetas-del-sistema`).
- **Interfaz móvil servida por el host sin firma de publicador.** El teléfono
  ejecutaría lo que un host comprometido le mande. El compañero de Meltemi
  lleva su interfaz dentro del APK firmado.
- **Leer los transcripts privados de cada agente en disco** para listar
  sesiones ajenas. Si un agente lista y carga sus sesiones por ACP, se usa eso
  (`adoptar-sesiones-de-fuera`, sin abrir); si no, no.
- **Un WebSocket propio con cifrado propio.** §3 y §6: el transporte remoto es
  el SSH del usuario.
- **Banderas remotas, cortes de emergencia y cohortes A/B.** §9.
- **Motor de dictado y modelos embarcados.** `dictado-del-sistema` usa el del
  sistema operativo.
- **Runtime sin endurecer.** No aplica a Tauri en esa forma, pero el principio
  sí: `release-endurecida` mide lo propio en cada release.
- **Mascota de escritorio, aviso para pedir estrellas, muro de features.** No
  es una prohibición constitucional; es el design system: nada decora.

---

## 7. La lente de diseño

Toda change de este plan que toque una superficie pasa por la habilidad
`ui-ux-pro-max` (141 reglas de UX en diez categorías por prioridad, más la
lista de entrega para interfaces móviles). Lo que salió de aplicarla:

**Coincide con el design system de Meltemi**, y por eso no cambia nada: el
patrón recomendado para una herramienta densa de desarrollo es «cromo de
aplicación: barra lateral + tabla filtrable + panel de detalle», estilo suizo
minimalista, bordes de 1 px, insignias semánticas de estado y movimiento
sutil. Es lo que `docs/ux/design-system.md` ya dice.

**Se rechaza**, con la razón:

- La tipografía sugerida (IBM Plex Sans y JetBrains Mono desde Google Fonts):
  Meltemi no embarca fuentes ni carga nada remoto.
- El acento verde sugerido (`#22C55E`): el acento es el azul egeo de la marca.
- «Modo claro por defecto» como antipatrón: Meltemi sigue al sistema.

**Se adopta como criterio de aceptación**, porque eran huecos:

| Regla | Dónde muerde en este plan |
|---|---|
| Enter durante la composición IME no envía (`ime-composition-enter`) | compositor: usuarios de japonés, chino y coreano hoy envían a medias |
| Todo arrastre tiene alternativa de un solo puntero y de teclado (`dragging-alternative`, WCAG 2.2 AA) | reordenar la cola, mover pestañas, partir paneles |
| Lo flotante no tapa el control enfocado (`focus-not-obscured`) | bandeja de permisos, avisos, barra del compositor |
| Un contador que cambia se anuncia como frase completa y sin mover el foco (`contextual-live-badge-updates`) | «3 sesiones te esperan», no «3» |
| Los errores persisten hasta resolverse; solo las confirmaciones se van solas en 3–5 s (`persistent-errors`, `toast-dismiss`) | «no enviado», conexión, permisos |
| Un envío fallido conserva lo escrito (`keep-input-on-error`) | compositor y cola sin conexión |
| Objetivo táctil ≥ 44 pt en iOS y ≥ 48 dp en Android, con ≥ 8 de separación (`touch-target-size`, `touch-spacing`) | compañero: hoy el token es 44 px para todo |
| Objetivo de puntero ≥ 24 × 24 px CSS en escritorio (`web-target-size`) | botones de icono de la tira y de las filas |
| La acción destructiva no descansa bajo el pulgar y pide confirmación (`destructive-emphasis`, `confirmation-dialogs`) | denegar, revertir, descartar |
| Listas de más de 50 elementos, virtualizadas (`virtualize-lists`) | transcript largo, cola, bandeja de atención |
| Rutas e identificadores largos se parten sin romper la fila (`long-token-wrapping`) | filas de herramienta, recibo de sesión |
| La salida es más corta que la entrada y toda animación se puede interrumpir (`exit-faster-than-enter`, `interruptible`) | pliegue del turno, llegada de filas |
| Volver atrás conserva desplazamiento y estado; toda pantalla clave tiene enlace profundo (`state-preservation`, `deep-linking`) | compañero: del aviso a la sesión |
| Háptica solo para confirmar, nunca como adorno (`haptic-feedback`) | aprobar y denegar en el teléfono |

La change `guardia-de-diseno` convierte esa tabla en una lista de entrega y en
comprobaciones automáticas. Hasta que exista, cada change la cita a mano.

---

## 8. Decisiones del propietario (2026-12-11)

1. **Delegación entre agentes: sí, gobernada.** Herramientas MCP servidas por
   el daemon; cada trabajador es una sesión normal en su calle; solo una
   persona aprueba permisos; profundidad y cantidad acotadas.
2. **Sesiones con agenda: receta con el planificador del usuario.** Ninguna
   capacidad nueva en el daemon.
3. **Compañero móvil: los cuatro verbos, pulidos.** Sin enmienda fundacional.
4. **Profundidad del plan: paraguas completo y una propuesta por change.**
   Design, specs y tasks de cada hija, al llegar al frente.

---

## 9. Lo que no se pudo medir

- La app de Orca **en ejecución**: nada se instaló ni se abrió. Los tiempos,
  el consumo de memoria y el comportamiento real de la interfaz salen del
  código y de las capturas del repositorio, no de una observación.
- El contenido del instalador NSIS de Windows y sus fusibles: se leyó el zip
  de macOS en su lugar.
- El manifiesto del APK (permisos, componentes exportados): sin JADX.
- El grafo completo de `app.asar`: cuatro fuentes agotaron el presupuesto.
- La validez criptográfica de cualquier firma: REA lee la estructura.
- El runtime endurecido de los binarios de macOS de Meltemi y la firma del
  DMG: hace falta un host macOS.
- Si `-C control-flow-guard` cambia el tamaño o el arranque de `meltemid` de
  forma apreciable: lo mide `release-endurecida`.

## Anexo — reproducir

- Fuente: `git clone --depth 1 https://github.com/stablyai/orca.git`, commit
  `6c34183666c9028dcb38b6716a2dea60d8909f34`.
- Artefactos: releases `v1.4.306` y `android-v0.0.77` de `stablyai/orca`;
  release `v0.2.42` de este repositorio.
- El paquete de evidencia de REA (29 registros, 117 MB) quedó en el directorio
  temporal de la sesión de trabajo y no se versiona; los identificadores de
  arriba son los suyos y las sumas permiten rehacerlo.
- El orden de las changes está en `docs/plan-de-cambios.md` («Orden de
  abordaje tras la segunda lectura de Orca») y en el paraguas
  `.meltemi/changes/segunda-lectura-de-orca/`.
