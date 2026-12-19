<!-- SPDX-License-Identifier: Apache-2.0 -->
# Replanteo de sesiones y flota — análisis

_2026-12-18 · `main` @ ae19749 (v0.2.57) · instalado en la máquina del
propietario: v0.2.56 · Orca `stablyai/orca` v1.4.314. Continúa
`comparativo-orca-2026-12-11.md` y no lo repite. Maqueta:
`docs/ux/mockups/replanteo-sesiones-y-flota.html`._

Este documento es el análisis previo a un paraguas de changes. No aprueba ni
implementa nada: ordena lo que el propietario pidió, lo que el código hace hoy
y lo que habría que cambiar, con la evidencia de cada afirmación.

---

## 0. El pedido

El propietario, con cuatro capturas del escritorio v0.2.56:

1. Quitar el botón «Actualizaciones» de la franja superior. La consulta corre
   en segundo plano y un aviso dice que hay versión nueva.
2. La flota como árbol: cada agente con sus configuraciones debajo (cuenta A,
   cuenta B, clave A, clave B), y cada configuración con su propio harness.
3. Vincular una cuenta con un botón que abra el inicio de sesión en una
   ventana privada, para enlazar varias cuentas del mismo proveedor.
4. Las sesiones no se bloquean al terminar. Se retoman con su contexto, como
   en Claude Code, Codex y Orca. Un proyecto tiene varias sesiones y agentes.
5. Todo se configura por sesión: agente, esfuerzo, harness, skills y
   servidores MCP.
6. La interfaz se acerca a la de Orca.

---

## 1. Lo que hace Meltemi hoy

Cada fila se comprobó leyendo el árbol. «Registro local» es el directorio de
datos del propietario, leído sin modificarlo.

### 1.1 Actualizaciones

| Hecho | Evidencia |
|---|---|
| El botón de la franja está siempre visible y solo cambia de color cuando hay versión | `desktop/ui/src/lib/components/DesktopMenu.svelte:145-162` |
| Lo exige un requisito de una change abierta, no de las specs vivas | `escritorio-compacto`, `specs/gui-shell/spec.md:58-60` (E6) |
| El aviso flotante **ya existe**: tarjeta abajo a la derecha con «Novedades», «Actualizar» y «Ahora no» | `desktop/ui/src/lib/components/UpdateNotice.svelte`, montada en `App.svelte:860` |
| La consulta corre **solo al abrir**, como mucho una vez al día. No hay temporizador: una aplicación abierta varios días no vuelve a consultar | `App.svelte:263`, `core/meltemi-client/src/updates/prefs.rs:19`, `desktop/ui/src/lib/updates.ts` (sin `setInterval`) |
| Nada se descarga en segundo plano. Se descarga al pulsar «Actualizar», o al salir si el usuario lo activó | `desktop/src/updates.rs:155-204`, `App.svelte:455-491` |

El pedido 1 está casi hecho. Faltan dos cosas: quitar el botón y consultar
también con la aplicación abierta.

### 1.2 Flota y cuentas

| Hecho | Evidencia |
|---|---|
| «Cuenta», «perfil» y «suscripción» son **un solo registro**: el perfil de lanzamiento (nombre, agente, entorno, modelo, esfuerzo) | `core/meltemid/src/config.rs:50-72` |
| «Añadir cuenta» y «Añadir perfil» llaman a la misma función; la etiqueta depende de si el registro declara la variable de contexto | `desktop/ui/src/lib/views/Fleet.svelte:111-115, 301-303` |
| El nombre debe ser kebab-case. «Test» se rehúsa | `core/meltemid/src/subscriptions.rs:37-45`, `server.rs:2983-2987` |
| El rehúso aparece arriba de **todas** las vistas, en inglés, y no se cierra solo | `Fleet.svelte:149-152`, `notices.ts:54-59`, `App.svelte:705` |
| Tras «Vincular», el daemon crea un directorio vacío y un perfil. La interfaz muestra **dos líneas de comando para copiar**. Nadie abre un navegador | `server.rs:3031, 3062-3084`, `Fleet.svelte:203-218` |
| Esa frontera está escrita: «login compuesto y jamás ejecutado» | spec viva `fleet-catalog`, requisito de `vincular-suscripciones` |
| El harness por agente solo acepta ids del catálogo. **No se puede asociar a una cuenta** | `core/meltemid/src/harness.rs:157-163` |
| Las reglas de usuario se escriben en la carpeta por defecto del agente, calculada con el entorno del daemon y no con el del perfil | `core/meltemid/src/user_scope.rs:145-157` |
| El adaptador de Claude **rehúsa** una sesión cuya credencial es una clave de API | `core/meltemi-adapters/src/claude/surface.rs:80-87`, nota legal en `fleet-registry.toml:150` |
| De diez filas, ocho dicen «no detectado» con los mismos dos botones | captura 2 del pedido |

Una consecuencia que se infiere y no se probó: una cuenta vinculada arranca
con `CLAUDE_CONFIG_DIR` apuntando a un directorio vacío, así que no ve las
skills, los ajustes ni el `CLAUDE.md` de usuario de la carpeta por defecto.

### 1.3 Sesiones

| Hecho | Evidencia |
|---|---|
| Una sesión de Meltemi es un proceso de agente y una sesión ACP | `core/meltemid/src/acp.rs:241-248, 410-430` |
| Una sesión que espera termina sola a los 15 min, al quedar sin cliente conectado pasada la gracia, o al superar tres sesiones en espera | `config.rs` (`idle_timeout`, `no_client_grace`, `max_idle_sessions`), `acp.rs:1079-1104` |
| Reanudar existe: ACP `session/load`, que el adaptador de Claude traduce a `claude --resume` | `core/meltemi-adapters/src/claude/mod.rs:741, 771-797` |
| Solo es reanudable la sesión que **terminó bien**. El id de la sesión del agente se guarda al cierre limpio y en ningún otro momento | `session_finalize.rs:118-130` frente a `:196-232`; `session_index.rs:86-92` |
| Tras un error, una caída del proceso o un reinicio del daemon, la sesión no se puede retomar, aunque el CLI conserve la conversación en su disco | misma evidencia; el id ya se conoce al abrir, en `acp.rs:431` |
| El adaptador de Codex no reanuda nunca | `core/meltemi-adapters/src/adapter.rs:143-145`; propuesta `codex-reanudar-y-mcp` |
| Reanudar crea **otra sesión**, enlazada por `resumed_from`. El historial se parte en eslabones | `server.rs:2728-2953` |
| El compositor se desactiva cuando la sesión no está viva ni es reanudable | `desktop/ui/src/lib/views/SessionDetail.svelte:710-715, 1547-1548` |
| Si el arranque falla, la cola se descarta sin evento y el mensaje queda «encolada» para siempre | `desktop/ui/src/lib/conversation.ts:331-358`, `session_finalize.rs:196-232` |
| La causa mostrada sale de una expresión regular sobre el detalle. El texto real solo está en «Registro» | `desktop/ui/src/lib/session-failure.ts:9` |
| La pestaña sin título muestra agente y hora, sin fecha | `desktop/ui/src/lib/components/SessionTabs.svelte:88` |
| No hay memoria ni traspaso de transcript entre sesiones | sin código que lo haga en `core/meltemid/src` |

### 1.4 Configuración por sesión

| Palanca | Hoy |
|---|---|
| Agente y perfil | Al crear. Cambiarlo abre otra sesión sin contexto compartido (`SessionDetail.svelte:195-206`) |
| Modelo y esfuerzo | Al crear y entre turnos, si el agente los anuncia (`server.rs:2400-2575`) |
| Autonomía | Al crear (`manual`, `semi`, `autonomous`) |
| Servidores MCP | Una sola lista, de la configuración de usuario y de proyecto, igual para toda sesión (`free_session.rs:201`) |
| Skills | Meltemi no las gestiona. Llegan solo por un perfil de Forge, y solo con el adaptador de Claude (`forge.rs:155-159`, `claude/mod.rs:866-870`) |
| Harness (reglas) | Por ámbito de directorio; no se elige por sesión |

### 1.5 La sesión de la captura

El registro local dice que esa sesión es del **16 de agosto de 2026**, 08:36
hora local, no de hoy. Arrancó con un adaptador de desarrollo
(`C:\forge\agentic-ide\target\release\meltemi-claude-acp.exe`) y falló con
`provider_handshake_failed`: «the CLI did not announce the session within 60
seconds». El mensaje «Hola c[omo estas?» nunca salió. La pantalla muestra
«08:36:06» sin fecha, dice que el CLI «rechazó la conexión» y deja el
compositor desactivado.

### 1.6 El video del 18 de diciembre

El propietario grabó 3 min 25 s del escritorio v0.2.57 con una sesión real:
«Crea 3 agentes uno para review otro para codear y otro para plan», Claude
Code, proyecto `Scheduled`. Se revisó cuadro a cuadro y contra el registro de
esa sesión (`46d7330a…`). Esta sección es lo que se ve; lo que el propietario
dice está en 1.7.

| Lo que se ve | Causa | Evidencia |
|---|---|---|
| Doce permisos en cuatro minutos para una sola instrucción, incluida una búsqueda de solo lectura dentro del proyecto | La sesión corre sin modo de autonomía y sin reglas, así que todo pregunta. El modo se elige bajo «Opciones» | registro: 12 `permission_requested`, 11 `permission_decided`; `Home.svelte:136` |
| Solo «Allow once» y «Reject», en inglés | El adaptador de Claude arma esas dos opciones con texto fijo. No ofrece «siempre» porque el canal del CLI contesta de una en una | `core/meltemi-adapters/src/claude/permission.rs:131-132, 505-520` |
| Cada permiso se anuncia en ocho sitios: aviso fijo arriba, píldora «1 esperando», tarjeta en el transcript, lista en el compositor, cubeta de la barra lateral, contador de «Permisos», barra de estado y título de la ventana | Son señales de changes distintas, nunca reunidas | cuadros 0:06, 0:42, 0:56 |
| Un aviso fijo por permiso, con el identificador de la sesión, que se apila («+6 anteriores»), no se cierra solo y aparece en todas las vistas | `permission/request` empuja un aviso de tono `warn`, y solo el tono `info` caduca | `desktop/ui/src/lib/stores.ts:663-671`, `notices.ts:54-59` |
| Los avisos empujan todo el contenido hacia abajo. Con tres avisos, la conversación empieza a media pantalla | Los avisos van en el flujo, entre la barra superior y la vista | `App.svelte:705`; cuadro 0:56 |
| Líneas `agent_update {"update":{"sessionUpdate":"agent_thought_chunk",…}}` en la conversación | Un trozo de pensamiento con texto vacío no se clasifica y cae a la línea de sistema, que pinta el JSON | `desktop/ui/src/lib/conversation.ts:246-250, 370-375`; registro: 8 trozos vacíos |
| «la sesión espera tu decisión sobre search / edit / other» | La clase de herramienta de ACP se muestra tal cual | `messages.ts:643` |
| La misma llamada aparece dos veces: la fila de la herramienta y una tarjeta «permiso», ambas con «concedido · en Meltemi» | Dos representaciones del mismo hecho | cuadros 0:34, 0:52 |
| Las tres escrituras fallan con `ENOENT … mkdir`. Windows muestra «Controlled folder access blocked claude.exe» | El proyecto está en Documentos y el acceso controlado a carpetas de Windows bloquea al CLI. Meltemi muestra el error del agente y no la causa | registro: 3 `tool_call_update` fallidos; cuadro 0:52 |
| Antes de permitir una escritura no se ve qué se va a escribir | La tarjeta muestra la ruta, no el contenido | cuadro 0:42 |
| En «Nueva sesión» la ficha del agente dice «el del proyecto» y luego «sin resolver» | La ficha nombra la regla de resolución, no el agente que va a correr | cuadro 2:02 |
| «Proyecto» abre «Este directorio no es un proyecto Meltemi» con el botón «Proponer un cambio» | La vista es la del método (specs y changes), no la de la carpeta | cuadro 3:10 |
| Proyectos de prueba ya borrados siguen en la barra lateral con «raíz ausente» y un párrafo cada uno | El registro de proyectos conserva carpetas temporales de pruebas de agosto | cuadro 1:10; `projects/index.jsonl` |
| Consumo: tokens «no reportado» | Conocido; es `extension-acp-usage` | cuadro 3:14 |
| Seis franjas antes de la conversación: menús, barra superior, avisos, pestañas, cabecera y participantes | Cada change añadió la suya | cuadro 0:56 |

De esta lista, la propuesta inicial solo cubría la fecha de la cabecera, el
compositor bloqueado, la flota y el botón de actualizar. Lo demás es nuevo.

### 1.7 Lo que el propietario dice en el video

La narración se transcribió después, en la propia máquina, con
`faster-whisper` y el modelo `small`. Es una transcripción automática: el
sentido es claro y alguna palabra suelta no lo es. En su orden:

1. Una opción de **permitir siempre** y un modo «YOLO» de permiso total, con
   advertencia, como el de Claude Code. «Preguntando cien veces antes de
   ejecutar algo» dan ganas de abandonar el proyecto.
2. Un **parpadeo** de la aplicación, y los mensajes que se **apilan** arriba.
3. La barra lateral **no se puede ensanchar ni estrechar**.
4. La sesión que termina y no deja seguir.
5. En «Nueva sesión», **Enter no hace nada**. Debería enviar, y Mayús+Enter
   saltar de línea.
6. Fijar el nivel de autonomía y lo demás que es propio de cada agente.
7. Quitar «Actualizaciones» de la franja.
8. La flota como plegable: abrir un agente y añadirle cuentas (la propia, la
   del trabajo, una clave de API, otra).
9. Al vincular, que se abra el navegador en una ventana privada, sin copiar
   nada a mano.
10. La presentación del adaptador en el panel de la flota.

Cierra con «corrijamos esto primero».

Dos de esos puntos tienen una causa concreta en el código:

| Síntoma | Causa | Evidencia |
|---|---|---|
| El parpadeo: cada dos segundos, durante medio segundo, desaparecen la píldora «1 esperando», el contador de Permisos y la lista de decisión, y la tarjeta dice «esta petición ya no está pendiente» | El puente consulta el estado del daemon cada 2 s y emite el estado de conexión cada vez. La interfaz, a cada emisión, vacía la cola de permisos y la vuelve a pedir, junto con proyectos, sesiones, cambios e identidad. Mientras la cola está «cargando», pulsar una opción no hace nada | `core/meltemi-client/src/bridge.rs:36, 392, 452`; `desktop/ui/src/lib/daemon.ts:82-84`; `desktop/ui/src/App.svelte:278-287`; `stores.ts:418-422, 437` |
| «Cien veces»: de los doce permisos, cuatro llamadas lo pidieron **dos veces** con el mismo identificador, la segunda al instante de conceder la primera | Sin determinar. Ocurre en las tres escrituras y en el comando que crea un directorio; no en las lecturas dentro del proyecto | registro de la sesión `46d7330a…`: pares de `permission_requested` con el mismo `toolCallId` |

Otros tres puntos se confirman leyendo:

- El ancho de la barra lateral no se ajusta. El único arrastre que tiene
  reparte la altura entre los destinos y el árbol de proyectos
  (`Sidebar.svelte:405-424`); lo demás es plegarla a su riel.
- En los dos compositores solo envía Ctrl+Enter (`Home.svelte:487`,
  `SessionDetail.svelte:895`). Es una regla escrita del design system.
- El modo «Autónomo» ya existe y deja pasar todo salvo lo irreversible y lo
  que sale del árbol del proyecto (`core/meltemid/src/permissions.rs:205-250`).
  Un permiso total no existe: `modos-de-autonomia` lo dejó fuera por escrito
  («Bypass no existirá») y la constitución §3 lo impide.

---

## 2. Lo que hace Orca hoy en estos puntos

Leído en su documentación y en sus notas de versión; nada se ejecutó.

- **Sesiones.** Un daemon propio sostiene los procesos, así que cerrar la
  aplicación no los mata. Al salir un agente, la pestaña ofrece reiniciarlo.
  Para retomar usa el comando de reanudación del propio CLI. Un panel lista
  las conversaciones que cada CLI guarda, con «Reanudar». La hibernación
  detiene agentes ociosos a los 30 min y los reanuda al enfocar la pestaña.
- **Cuentas.** Varias cuentas de Claude o de Codex, cada una con su carpeta
  aislada. Un chip de la barra de estado cambia de cuenta.
- **MCP y skills.** Una lista de servidores con un interruptor por agente y
  por espacio de trabajo. Una página de skills que lee las carpetas de cada
  agente.
- **Actualizaciones.** Tarjeta abajo a la derecha con notas de versión y un
  botón. Se puede reducir a una píldora de la barra de estado.
- **Cromo.** Barra lateral de proyectos con sus sesiones anidadas (glifo de
  estado, icono del agente, título, edad), pestañas arriba, panel derecho y
  una barra de estado fina.

**Lo que no se copia**, porque ya está decidido en
`comparativo-orca-2026-12-11.md` §6: acceso total por defecto, hooks escritos
en la configuración del agente, lectura de transcripts privados de cada CLI,
uso leído con el token del llavero y cambio automático de cuenta al llegar al
límite.

---

## 3. El replanteo en dos ideas

**La conversación es lo que dura; el proceso es un recurso.** Hoy la unidad
visible es el proceso: cuando muere, la sesión «termina». La unidad pasa a ser
la conversación, que reúne todos sus tramos. Cerrar un proceso ocioso sigue
siendo correcto, porque cuesta memoria; lo que cambia es que escribir en una
conversación en pausa la retoma.

**La configuración es un nodo con lo suyo.** Agente y cuenta forman una
configuración con nombre. De ella cuelgan el acceso, el harness, el perfil de
Forge, los servidores MCP y los valores por defecto. La sesión hereda de su
configuración y puede ajustar lo que el agente permita.

---

## 4. Changes propuestas

Nombres provisionales. Cada una nace con su propuesta; design, specs y tasks
al llegar al frente, como en `segunda-lectura-de-orca`.

| Change | Vía | Qué cambia | Specs | Relación con lo abierto |
|---|---|---|---|---|
| `aviso-de-version-en-calma` | rápida | Sale el botón de la franja. La consulta se repite cada 24 h con la aplicación abierta. «Más tarde» deja una píldora en la barra de estado | `gui-shell`, `update-channel` | Enmienda E6 de `escritorio-compacto` |
| `conversacion-que-continua` | completa | El id del agente se guarda al abrir. Los tramos se leen como un hilo. El compositor nunca se desactiva: retoma, reintenta o continúa con el registro. Estado «en pausa». Fecha en la cabecera. Causa real del fallo | `acp-session`, `session-history`, `gui-shell`, `tui-shell`, `cli-contract` | Sustituye el texto «Este agente terminó» de `sesion-con-agentes`. Usa el traspaso de `bifurcar-y-traspasar` |
| `pulido-de-la-sesion` | rápida | Lo que el video muestra roto o molesto y no pide decisión: la cola de permisos deja de parpadear (se vacía solo al cambiar de conexión, no a cada consulta de estado); ningún aviso fijo por permiso pedido ni por decisión enviada; un trozo de pensamiento vacío no pinta nada y ninguna línea muestra JSON del protocolo; las opciones de permiso y las clases de herramienta se dicen en el idioma de la interfaz; Enter envía y Mayús+Enter salta de línea, sin enviar durante una composición IME; el ancho de la barra lateral se ajusta con arrastre y con teclado | `gui-shell`, `attention-notices` | **Enmienda** el acorde de envío de `sesiones-en-la-barra` y del design system. Relacionada: `pensamiento-a-la-vista` |
| `permisos-sin-ruido` | completa | El permiso se decide en un solo lugar, en la conversación. «Permitir siempre» como regla de Meltemi, precisa y visible, de sesión o de proyecto. Una llamada no pregunta dos veces. Se ve el contenido antes de permitir una escritura. La autonomía es una ficha del compositor, con «Autónomo» a un gesto, y se ofrece cambiarla tras varias preguntas | `permission-rules`, `gui-shell`, `tui-shell`, `own-adapters`, `attention-notices` | Trae al frente `regla-precisa-en-la-bandeja`. Usa los modos de `modos-de-autonomia` |
| `modo-sin-preguntas` | completa, con enmienda constitucional | Un modo de permiso total por sesión: se activa a mano con advertencia, nunca es el valor por defecto, queda escrito en el registro y a la vista en el compositor, y un `deny` del usuario sigue ganando | `permission-rules`, `acp-session`, las tres superficies; constitución §3 | **Enmienda** la constitución §3 y «Bypass no existirá» de `modos-de-autonomia` |
| `barra-de-trabajo` | completa | Barra lateral de proyectos y conversaciones como contenido principal. Destinos en un riel. Franja única. Panel de sesión plegable. Los avisos pasan a una bandeja y dejan de empujar el contenido. «Proyecto» se llama por lo que es y no aparece sin `.meltemi/`. Los proyectos sin carpeta van a un grupo plegado con «Reubicar» y «Olvidar». La conversación empieza a menos de 120 px del borde superior | `gui-shell`, `project-registry` | Revisa «controles plegables sobre panel permanente» de `escritorio-compacto` |
| `carpeta-protegida-a-la-vista` | rápida, por verificar | `meltemi doctor` y la apertura de un proyecto avisan cuando la carpeta está bajo el acceso controlado de Windows y el CLI del agente no está permitido | `cli-contract`, `gui-shell` | Ninguna |
| `flota-en-arbol` | completa | Agente → configuraciones, plegable. Un solo nombre para cuenta, perfil y suscripción. Nombre libre con identificador derivado. Error junto al campo y traducido. Lo no instalado, en un grupo plegado. Las capas (CLI y adaptador) pasan a un detalle técnico que no parte las rutas letra a letra | `fleet-catalog`, `gui-shell`, `tui-shell`, `cli-contract` | Continúa `flota-por-suscripcion` |
| `entrar-desde-la-flota` | completa | Un botón lanza el inicio de sesión del CLI oficial en la carpeta de la configuración, con opción de ventana privada. El estado lo responde el CLI | `fleet-catalog`, `gui-shell`, `tui-shell` | **Enmienda** «login compuesto y jamás ejecutado» |
| `configuracion-con-lo-suyo` | completa | Harness por configuración. Las reglas de usuario llegan a la carpeta de la cuenta vinculada. Valores por defecto de MCP, perfil de Forge y autonomía. Acceso por clave de API, declarado | `agent-harness`, `fleet-catalog`, `own-adapters`, `mcp-passthrough` | **Enmienda** la guarda D4 de `adaptadores-propios-acp` |
| `sesion-a-medida` | completa | Servidores MCP y skills elegibles por sesión, visibles en el panel y aplicados al retomar | `mcp-passthrough`, `agent-harness`, `acp-session`, `gui-shell` | Absorbe `mcp-a-la-vista`. Toca la decisión de `un-solo-dueno-del-harness` |

### Orden propuesto

El propietario cerró el video con «corrijamos esto primero», así que lo del
video va delante:

1. `pulido-de-la-sesion` y `aviso-de-version-en-calma`: vía rápida las dos.
   Entre ambas quitan el parpadeo, la pila de avisos, el JSON de la
   conversación, el botón de la franja, y dan Enter para enviar y una barra
   lateral que se ensancha.
2. `permisos-sin-ruido`: «permitir siempre», la autonomía a la vista y la
   pregunta doble. Es lo que hoy impide usar una sesión real.
3. `modo-sin-preguntas`: en cuanto el propietario firme la enmienda.
4. `conversacion-que-continua`: de ella depende la barra.
5. `flota-en-arbol` y `entrar-desde-la-flota`, juntas.
6. `barra-de-trabajo`: lo que más se ve del parecido con Orca.
7. `configuracion-con-lo-suyo`.
8. `sesion-a-medida`.

`carpeta-protegida-a-la-vista` entra cuando se verifique que la protección se
puede leer sin privilegios.

`codex-reanudar-y-mcp` sigue donde está: sin ella, una conversación de Codex
solo puede continuar con el registro.

---

## 5. Lo que choca con decisiones escritas

Cinco puntos del pedido contradicen una decisión anterior del propietario.
En el video confirmó de viva voz el 1 y el 2, y pidió el 4 y el 5. El 3 sigue
sin respuesta.

1. **El inicio de sesión lo lanza Meltemi.** `vincular-suscripciones` dejó
   fuera «ejecutar o verificar logins». Lanzar `claude auth login` del CLI
   oficial y preguntarle su estado cabe en la constitución §2: lo ejecuta el
   binario oficial y Meltemi no lee la credencial. La ventana privada pide un
   paso más, que el design debe resolver sin leer la salida del CLI si es
   posible.
2. **Claves de API en Claude Code.** El adaptador rehúsa hoy cualquier
   credencial que no sea la sesión iniciada, para que una suscripción nunca
   pase a cobrar por clave en silencio. Con una configuración que **declara**
   «clave de API», la guarda se conserva para las demás y deja de aplicar a
   esa. Meltemi sigue sin guardar la clave: la guarda el CLI en su carpeta, o
   se nombra una variable de entorno. La nota legal del registro cambia.
3. **Skills por sesión.** El 11 de diciembre se decidió que skills, hooks y
   subagentes llegan solo por un perfil de Forge. Dos salidas:
   - (a) El IDE **elige entre lo que ya está en disco** y lo entrega con las
     banderas oficiales del CLI. Forge sigue siendo quien crea, versiona y
     distribuye. Recomendada: el IDE queda completo sin Forge, que es una
     promesa del producto.
   - (b) Se mantiene la decisión: sin perfil de Forge, el IDE solo muestra las
     skills que el agente va a cargar y no deja elegir.

---

4. **Un modo de permiso total.** La constitución §3 dice que lo irreversible
   pide aprobación explícita «incluso en modo autónomo», y
   `modos-de-autonomia` escribió «Bypass no existirá: es frontera
   constitucional». Hacerlo es enmendar la constitución, que solo el
   propietario firma. Lo que la enmienda debería conservar para que el
   gobierno siga siendo la diferencia del producto: se activa por sesión y a
   mano, con advertencia; nunca es un valor por defecto ni se hereda de un
   repositorio; el registro apend-only y el punto de restauración siguen; y
   un `deny` escrito por el usuario gana siempre. Falta decidir qué pasa sin
   ningún cliente conectado, donde hoy se deniega.
5. **Enter envía.** El design system y `sesiones-en-la-barra` fijaron
   Ctrl+Enter para despachar y Ctrl+Mayús+Enter para encolar. Pasa a ser:
   Enter envía y, con un turno en curso, encola; Mayús+Enter salta de línea; los
   dos acordes se conservan. Que Enter interrumpiera costaría el trabajo del
   turno a quien lo pulsa por costumbre.

---

## 6. Lente de diseño

Reglas de `ui-ux-pro-max` que muerden en este plan, además de la lista de
`comparativo-orca-2026-12-11.md` §7:

| Regla | Dónde |
|---|---|
| El error va junto al campo y enlazado con `aria-describedby`; no solo arriba | nombre de la configuración |
| El envío no se desactiva de antemano: se valida al pulsar y se dice qué falta | «Crear e iniciar sesión», compositor |
| Un envío fallido conserva lo escrito | mensaje que no salió al fallar el arranque |
| Un estado vacío trae mensaje y acción | agente sin cuentas, proyecto sin conversaciones |
| Los errores persisten; solo las confirmaciones se van solas | aviso de versión (se queda), «cuenta creada» (se va) |
| Estado con forma y palabra, nunca solo color | glifos de la barra lateral y del árbol |
| Lo flotante no tapa el control enfocado ni mueve el contenido | tarjeta de versión |

El skill no trae una guía para vistas en árbol. El árbol de la flota y el de
la barra lateral siguen el patrón `treegrid` de WAI-ARIA: flechas para
recorrer y plegar, Inicio y Fin, y nivel anunciado. Es criterio general, no un
resultado de su base.

Se mantiene lo ya rechazado en diciembre: ni la tipografía ni el acento verde
que el skill sugiere. Mandan los tokens de `design-system/`.

---

## 7. Lo que no se verificó

- Que `claude auth login` respete `BROWSER` o permita elegir navegador en
  Windows. De eso depende cómo se abre la ventana privada.
- El comportamiento real de una cuenta vinculada con su carpeta vacía.
- Un posible fallo en la resolución del harness cuando dos agentes comparten
  el nombre de una regla (`harness.rs`, resolución antes del filtro). Leído,
  no probado.
- Orca en ejecución: lo dicho sale de su documentación y sus notas de versión.
- La maqueta se revisó en el navegador a 1024 y 1280 px de ancho. No se probó
  con lector de pantalla ni en tema claro.
- **La narración del video** es una transcripción automática con el modelo
  `small`. Alguna palabra quedó dudosa (por ejemplo, qué advertencia quiere
  exactamente en el modo de permiso total).
- La causa del parpadeo se leyó en el código y coincide con el ritmo de 2 s
  medido en el video. No se reprodujo con una compilación corregida.
- Por qué una llamada pide permiso dos veces. Puede ser el CLI, que consulta
  dos veces cuando la llamada toca una ruta sensible, o el adaptador. Comprobado
  después: las cuatro parejas son idénticas en todos sus campos, así que una regla
  de sesión precisa las resolvería.
- Que el acceso controlado a carpetas de Windows se pueda leer sin
  privilegios de administrador, y que explique por sí solo el `ENOENT`. La
  coincidencia en el tiempo entre el aviso de Windows y los tres fallos es
  clara; la relación de causa no se probó.
- Que una regla de sesión baste para una búsqueda o una escritura repetida
  con el canal de permisos del CLI, que contesta de una en una.
