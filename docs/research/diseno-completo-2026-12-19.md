<!-- SPDX-License-Identifier: Apache-2.0 -->
# Diseño completo — decisiones del mantenedor

_2026-12-19 · `main` @ 07e8481 (v0.2.60). Continúa
`replanteo-sesiones-y-flota-2026-12-18.md`. Maqueta de todo:
`docs/ux/mockups/meltemi-completo.html`._

Esta página reúne, en el orden de entrega propuesto, las 72 preguntas que los catorce
diseños le hacen al mantenedor, cada una con su recomendación. No añade nada: cada tabla
se copió de la sección «Decisiones del mantenedor» del `design.md` de su change, en
`.meltemi/changes/<nombre>/`, que es donde está la razón de cada una. Si esta página y un
design difieren, manda el design.

Ninguna change tenía código al escribirse esta página. La aprobación podía darse entera
(«apruebo con las recomendaciones»), por change, o pregunta a pregunta.

**Aprobación.** `modo-sin-preguntas` se aprobó y se firmó el 2026-12-21. Las otras
trece se aprobaron el 2026-12-24 con sus recomendaciones: el mantenedor pidió implementar
«todos los features y las mejoras visuales que nos faltan», sin detenerse en cada
pregunta. Tres preguntas piden además su firma expresa, y quedan aplicadas y marcadas
como pendientes de ella, que es gate de archivo de su change: `entrar-desde-la-flota` P1,
`configuracion-con-lo-suyo` P1 y P3, y `sesion-a-medida` P1.

## Lo que pide una firma o revierte algo escrito

Las principales. Cada design nombra todas las suyas, con el archivo que contradicen.

| Qué | Change | Lo que cambia |
|---|---|---|
| Constitución §3 | `modo-sin-preguntas`, P1 | Una frase nueva: la persona puede renunciar, para una sesión y con un acto explícito, a aprobar lo irreversible. Texto en `enmienda.md` |
| «Bypass no existirá» | `modo-sin-preguntas`, P1 | Se deroga el D6 de `modos-de-autonomia`. Ningún modo salta el proxy: este concede a través de él |
| «Login compuesto y jamás ejecutado» | `entrar-desde-la-flota`, P1 | Meltemi lanza el inicio de sesión del CLI oficial cuando la persona lo pide. El daemon sigue sin ejecutar ninguno y nadie lee la carpeta |
| La guarda de la clave de API | `configuracion-con-lo-suyo`, P1 | Una configuración que declara «Clave de API» arranca con una. Las demás siguen protegidas |
| La terminal integrada como no-objetivo | `terminal-en-el-panel`, P1 | Se retira la enmienda de rumbo de `abrir-con-lo-tuyo`, que nunca se firmó. La frontera pasa a ser que el agente no usa la terminal |
| Skills solo por un perfil de Forge | `sesion-a-medida`, P1 | El IDE deja elegir entre las skills que ya están en disco |
| El aviso de error que no caduca | `avisos-que-se-van`, P1 | Todo aviso se va solo; el error queda «sin ver» en la bandeja |
| «Informar que terminó» | `conversacion-que-continua`, P1 | Nada termina: una conversación sin proceso está en pausa |
| `panel-dividido` | `paneles-a-un-gesto`, P1 | Se retira; la sustituye el panel lateral |
| El reparto ajustable y la sección «Abiertas» | `barra-de-trabajo`, P2 y P4 | Se retiran dos requisitos vivos de la barra lateral |
| Los cuatro ámbitos del harness (`rumbo/structure.md`) | `configuracion-con-lo-suyo`, P3 | Un quinto ámbito, usuario × configuración, solo en la raíz del usuario |
| El modo es de la sesión y no se guarda | `configuracion-con-lo-suyo`, P6 | Una configuración declara una autonomía por defecto, hasta «Autónomo» y nunca «Sin preguntas» |
| El teléfono solo dirige sesiones que existen | `conversacion-que-continua`, P5 | Retomar una conversación en pausa cuenta como dirigirla |
| Un servidor MCP del proyecto arranca sin más | `sesion-a-medida`, P3 | Espera a que la persona lo acepte, como las reglas de un repositorio ajeno |

## El orden propuesto

1. `modo-sin-preguntas`, con `herramientas-internas-del-agente` a su lado.
2. `avisos-que-se-van`.
3. `conversacion-que-continua`.
4. `paneles-a-un-gesto` y `terminal-en-el-panel`.
5. `chat-lateral`.
6. `barra-de-trabajo`.
7. `flota-en-arbol` y `entrar-desde-la-flota`.
8. `configuracion-con-lo-suyo`.
9. `sesion-a-medida`.

`reglas-de-un-repositorio-ajeno` y `carpeta-protegida-a-la-vista` no dependen de las demás.

## 1. `modo-sin-preguntas`

Un cuarto modo de autonomía, «Sin preguntas»: concede todo salvo lo denegado por escrito, los archivos de reglas de Meltemi y las preguntas del agente.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Firmas la enmienda de la constitución §3 con el texto de `enmienda.md`? | **Sí**. Conserva el registro, el punto de restauración y la denegación escrita, que son la diferencia del producto |
| P2 | ¿Qué sigue sin pasar aunque el modo esté activo? | **Tres cosas**: lo denegado por escrito, los archivos de reglas y configuración de Meltemi, y las preguntas del agente (D2) |
| P3 | ¿El modo dura un turno o toda la sesión? | **Las dos**, y la advertencia propone «este turno» (D4) |
| P4 | ¿Se puede activar desde el teléfono? | **Sí**, con dos pasos. Quien aprueba permisos uno a uno ya tiene ese poder (D9) |
| P5 | ¿Sigue concediendo con la aplicación cerrada? | **Sí**. Es como ya se comportan «Edita solo» y «Autónomo» (D6) |
| P6 | Al retomar una conversación, ¿vuelve sin preguntas? | **No**. Vuelve al modo que tenía antes (D5) |
| P7 | ¿Se puede arrancar una sesión ya sin preguntas? | **Sí**, con la misma advertencia. Nunca desde un archivo (D3) |

## 2. `herramientas-internas-del-agente`

Las herramientas que no tocan nada fuera del CLI, como `ToolSearch`, dejan de preguntar.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Una herramienta interna pasa sin preguntar en todos los modos salvo «Pregunta todo»? | **Sí** (D4). Preguntar por ella no protege nada y gasta la atención del comando siguiente |
| P2 | ¿Salir del modo plan del CLI cuenta como interna? El encargo lo da como ejemplo | **No**. Presenta un plan para que la persona lo apruebe: es una pregunta del agente, y esas las contesta una persona (D5). Entrar en modo plan sí, si la medida lo confirma |
| P3 | ¿La lista vive solo en el adaptador, sin archivo que la persona o un proyecto puedan ampliar? | **Sí** (D2). Un archivo sería una regla sin ruta ni comando, y un repositorio clonado podría traerla. Para lo demás está la propuesta `regla-por-herramienta` |
| P4 | ¿Un interruptor devuelve la pregunta, como `project-reads`? | **Sí** (D4). Quien no quiera esta concesión la apaga en su configuración, y un proyecto también puede |

## 3. `avisos-que-se-van`

Todo aviso flota en una esquina, vive 10, 15 o 20 s y se va solo. Lo que se fue queda en una bandeja.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Se va solo todo aviso, también un error y un vencimiento? | **Sí**. Quedan en la bandeja como «no vistos» hasta que se miran. Deroga «Avisos transitorios y avisos que se quedan» (D1, D4) |
| P2 | Dentro de la ventana, abajo a la derecha es donde se escribe y se decide. ¿Dónde va el aviso? | **Abajo a la derecha, por encima del compositor**, nunca sobre él. Arriba a la derecha como opción (D3) |
| P3 | Fuera de la ventana, ¿ventana emergente de Meltemi o notificación del sistema? | **La de Meltemi por defecto**: es la única que deja elegir esquina y vida. La del sistema queda como opción (D6) |
| P4 | ¿Qué avisa con la ventana en segundo plano? | **Lo que te espera, el turno que termina y la sesión que falla**, cada uno con su interruptor (D5) |
| P5 | ¿Cuánto vive? | **10 s por defecto**; 15, 20 y «hasta que lo cierre» (D2) |
| P6 | ¿Se puede permitir o rechazar desde el aviso? | **No**. Lleva a la conversación, donde se ve lo que se aprueba (D7) |
| P7 | ¿El aviso de versión nueva sigue la misma regla? | **Sí**. Al irse queda en la barra de estado, como hoy con «Más tarde» (D8) |

## 4. `conversacion-que-continua`

La conversación es lo que dura: se pausa y se retoma al escribir, y el compositor nunca se bloquea.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Nada «termina»? Toda conversación sin proceso queda en pausa, también la que la persona detiene y la que perdió su turno al caer el daemon. Enmienda «informar que terminó y no presentar el transcript como reanudable» de `gui-shell` y `tui-shell` | **Sí** (D3). Lo que se pierde es el turno, y eso se sigue diciendo |
| P2 | ¿Las cotas de la espera conservan sus valores: 15 min, 30 s sin cliente y tres en espera? | **Sí** (D3). Ahora pausan en vez de terminar, y cambiarlas es una línea de configuración |
| P3 | `session-history` dice que, sin carga de sesiones, la sesión es «inspeccionable pero no reanudable». ¿Se puede continuar con un informe de traspaso, trayéndolo de `bifurcar-y-traspasar`? | **Sí** (D5, D9). No se ofrece «retomar»: se ofrece otra cosa y se dice cuál. Sin esto, Codex retira el compositor |
| P4 | `permission-rules` dice que una regla de sesión «termina con su sesión» (aprobado el 19 de diciembre). ¿Sigue vigente tras una pausa? | **Sí, mientras el daemon siga vivo** (D8). Si no, cada pausa de 15 min devuelve las preguntas. No se reconstruye del registro |
| P5 | `mobile-companion` limita el teléfono a «dirigir sesiones existentes» y pide enmienda fundacional para ampliarlo. ¿Retomar una conversación en pausa desde el teléfono es dirigir? | **Sí** (D10). Es el mismo verbo sobre una conversación que existe. El teléfono sigue sin abrir conversaciones y sin editar el informe |
| P6 | ¿«En pausa» entra al vocabulario de estados con `‖`, gemelo `=` y `--text-muted`? | **Sí** (D3) |

## 5. `paneles-a-un-gesto`

Un panel junto a la conversación y un menú «+» que abre Cambios, Archivos, Registro, Tareas y Sesión.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Este panel sustituye a `panel-dividido`, que se retira? | **Sí**. Cubre lo que aquella buscaba (conversación y diff a la vez) sin convertir la ventana en un gestor de paneles |
| P2 | Tu captura trae «Browser». ¿Meltemi lleva un navegador dentro? | **No**. La webview no carga contenido remoto; un enlace se abre en tu navegador |
| P3 | ¿El panel nace cerrado? | **Sí**. A 900 px de ancho le quita sitio a la conversación; se abre con un gesto y cada conversación recuerda el suyo (D1) |
| P4 | ¿Qué muestra «Cambios»? | **Lo que cambió en la carpeta desde que empezó la sesión**, no todo lo que está sin confirmar (D3) |
| P5 | ¿«Tareas» sustituye a la franja del coordinador? | **Sí**. Devuelve esa altura a la conversación (D6) |

## 6. `terminal-en-el-panel`

Una terminal de la persona en ese panel. El agente no la usa.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | En septiembre propusiste escribir en el rumbo que Meltemi no lleva terminal integrada (`abrir-con-lo-tuyo`). No lo firmaste. ¿Se retira esa enmienda? | **Sí**. Se sustituye por una frontera más precisa: la terminal es de la persona y el agente no la usa (D1) |
| P2 | ¿Dónde corre el shell: en la aplicación de escritorio o en el daemon? | **En la aplicación**. En el daemon sería una consola remota por el puente (D2) |
| P3 | ¿Aceptas dos dependencias nuevas para esto? | **Sí**: `portable-pty` y `xterm.js`. Las dos declaran licencia MIT; se comprueba en la primera tarea (D3) |
| P4 | ¿Lo que se escribe en la terminal queda en el registro de la sesión? | **No**. Es trabajo de la persona, y su salida puede llevar secretos (D1) |

## 7. `chat-lateral`

Una segunda conversación al lado, que nace con contexto y pregunta antes de tocar.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿El lateral nace sabiendo de qué va la conversación principal? | **Sí**: con su historial real si el agente puede bifurcar, y si no con un resumen del registro. Siempre dice cuál (D2) |
| P2 | ¿Puede escribir archivos o ejecutar comandos? | **Solo preguntando cada vez**. Leer y buscar pasan; las reglas y los modos no valen en él (D3) |
| P3 | ¿Puede ser con otro agente? | **Sí**. Preguntarle a Codex por lo que hace Claude es el lema del producto (D4) |
| P4 | ¿Aparece en la barra lateral como una conversación más? | **No**. Cuelga de la suya; «Convertir en conversación» lo saca (D5) |
| P5 | ¿Se puede crear desde el teléfono? | **No por ahora**. El teléfono lo lee y lo sigue (D8) |

## 8. `barra-de-trabajo`

El armazón de la ventana: una sola franja, proyectos y conversaciones en la barra, destinos en un riel.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿«Nueva conversación» pasa de la franja a lo alto de la barra lateral? | **Sí**. Está junto a la lista donde aparece lo que crea (D2) |
| P2 | ¿Los destinos pasan a un riel al pie y desaparece el reparto ajustable entre navegación y proyectos? | **Sí**. El árbol se queda con todo el alto. Retira un requisito vivo (D3) |
| P3 | ¿Las cuatro cubetas con cabecera pasan a ser filas ordenadas, con «En pausa» como único grupo? | **Sí**. El mismo orden con menos líneas (D4) |
| P4 | ¿Sale la sección «Abiertas» de la barra lateral? | **Sí**. El árbol marca lo abierto y la tira de pestañas sigue ahí. Retira un requisito vivo (D5) |
| P5 | ¿«Proyecto» pasa a llamarse «Método» y solo aparece con `.meltemi/`? | **Sí**, también en la TUI (D6) |
| P6 | ¿La barra superior se funde con el menú en una sola franja? | **Sí**. Es lo que deja la conversación a menos de 120 px del borde (D1) |

## 9. `flota-en-arbol`

La flota como árbol agente → configuraciones, con un solo nombre y nombre libre.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿«Configuración» es el nombre único de cuenta, perfil y suscripción? | **Sí**. «Cuenta» ya nombra la cuenta Meltemi y «perfil», el de Forge (D2) |
| P2 | ¿La carpeta por defecto del CLI aparece como una configuración más, «Predeterminada»? | **Sí**. Toda sesión corre con una configuración, y lo que cuelga de ella tiene un solo sitio (D3) |
| P3 | ¿El identificador se deriva del nombre y no cambia al renombrar? | **Sí**. Nombra la carpeta donde el CLI inició sesión; moverla sería tocarla (D4) |
| P4 | ¿El agente al que solo le falta su CLI oficial va con lo no instalado? | **Sí**. Quien no instaló Codex no tiene un Codex a medias (D6) |

## 10. `entrar-desde-la-flota`

Un botón lanza el inicio de sesión del CLI oficial, con ventana privada.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Firmas la enmienda de «El login compuesto, jamás ejecutado» (spec `fleet-catalog`; `vincular-suscripciones`, D4 y D5)? | **Sí**, con cuatro límites: lo pide una persona, corre el CLI oficial en una terminal suya, el daemon no ejecuta ningún inicio de sesión y nadie lee la carpeta (D1) |
| P2 | ¿El daemon puede preguntar el estado al CLI y leer solo su código de salida? | **Sí**. Es la señal que `vincular-suscripciones` puso como condición (D3) |
| P3 | ¿El enlace de inicio de sesión puede pasar por un lanzador de Meltemi para abrirse en ventana privada? | **Sí**. El enlace no es la credencial, y el lanzador no lo guarda ni lo registra (D5) |
| P4 | Si el CLI no deja elegir navegador, ¿Meltemi lee su salida para tomar el enlace? | **No**. La persona lo pega una vez. Se revisa con `terminal-en-el-panel` (D5) |
| P5 | ¿El estado se pregunta al abrir la Flota, o solo cuando la persona lo pide? | **Al abrir la Flota y tras cada inicio de sesión**; nunca en segundo plano. Si la medición dice que es lento o que sale a la red, solo a petición (D3) |
| P6 | ¿Se ofrece «Cerrar sesión»? La maqueta del análisis lo pintaba | **No en este cambio**. Destruye una credencial, y `vincular-suscripciones` (D4) dijo que no son nuestras «ni para destruirlas» |

## 11. `configuracion-con-lo-suyo`

De cada configuración cuelgan su harness, sus valores por defecto y su acceso, también por clave de API.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Se enmienda la guarda D4 de `adaptadores-propios-acp`, y con ella el requisito vivo de `own-adapters` «Sesión headless de eventos JSON como sesión ACP», para que una configuración que declara «clave de API» arranque con una? Lo pidió de viva voz; la firma es suya | **Sí.** La guarda pasa a «solo el acceso declarado» y protege igual a la configuración de cuenta (D5) |
| P2 | ¿La nota legal de Claude Code cambia al texto de D6? | **Sí.** La vigente dice «never a mode that demands an API key» y dejaría de ser cierta |
| P3 | ¿El harness gana un quinto ámbito, usuario × configuración? `rumbo/structure.md` y `agent-harness` dicen cuatro | **Sí**, solo en la raíz del usuario; el orden entre usuario y proyecto no cambia (D1) |
| P4 | ¿Meltemi escribe su bloque de reglas en la carpeta de una cuenta vinculada? `fleet-catalog` dice que el daemon no lee ni lista esa carpeta | **Sí**, un solo archivo: el de instrucciones que el proveedor documenta, con consentimiento por destino (D2) |
| P5 | ¿Con el consentimiento dado, el bloque se pone al día al arrancar cada sesión? Hoy solo se escribe con `meltemi project` | **Sí.** Sin esto, una regla nueva no llega hasta que alguien se acuerda (D3) |
| P6 | ¿Una configuración declara una autonomía por defecto? `modos-de-autonomia` D7 y `permisos-sin-ruido` D7 dicen que el modo es de la sesión y no se guarda | **Sí**, hasta «Autónomo», a la vista en el compositor antes de enviar y solo desde el ámbito de usuario (D4) |

## 12. `sesion-a-medida`

Servidores MCP y skills elegibles por sesión.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿El IDE deja elegir skills por sesión? El D3 de `la-familia-como-plataforma` (11 de diciembre) dice que llegan solo por un perfil de Forge | **(a) Sí**: entre las que ya están en disco, solo en sesiones sin perfil, y sin crear ni guardar ninguna (D7). El IDE queda completo sin Forge. Con **(b)** queda lo que dice D8 |
| P2 | Para (a), ¿Meltemi lee el nombre y la descripción de las skills en las carpetas que el agente documenta, incluida la de una cuenta vinculada? `fleet-catalog` dice que esa carpeta no se lee ni se lista | **Sí**, solo los `SKILL.md` de esas carpetas; nunca ajustes, credenciales ni conversaciones (D7) |
| P3 | ¿Un servidor MCP que declara el proyecto espera a que la persona lo acepte? Cambia el escenario vivo «Servidor declarado una vez» de `mcp-passthrough` | **Sí.** Hoy un repositorio clonado hace que arranque un comando sin que nadie lo vea (D3) |
| P4 | ¿Los servidores que el agente trae en su propia configuración siguen entrando por defecto? | **Sí, como hoy**, pero a la vista y con un interruptor por sesión para dejarlos fuera (D4) |

## 13. `reglas-de-un-repositorio-ajeno`

Un `allow` que trae un repositorio no rige hasta que la persona lo acepta en su equipo.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Un `allow` del archivo del proyecto no rige hasta que lo aceptas en este equipo, y un `deny` rige siempre? | **Sí** (D1). Es el cambio entero |
| P2 | Al actualizar, ¿las reglas que ya hay en tus proyectos quedan sin aceptar? | **Sí**, una vez por proyecto (D4). No se puede distinguir la que creaste de la que llegó con un `git pull`, y darlas todas por buenas bendeciría el repositorio clonado ayer |
| P3 | ¿Se pueden revisar y aceptar las reglas de un proyecto desde el teléfono? | **No** (D7). El teléfono lo dice en la petición y decide esa petición. Aceptar reglas se hace en el equipo, con el archivo a mano |
| P4 | El encargo pide guardar la aceptación «en los datos del usuario». ¿Vale la carpeta de configuración? | **Sí** (D3). Sigue fuera del repositorio, y es la carpeta que el motor ya sabe proteger |

## 14. `carpeta-protegida-a-la-vista`

Se dice cuándo la carpeta está bajo el acceso controlado a carpetas de Windows.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | El encargo dice que lo lee el daemon. La spec viva `cli-contract`, «Diagnóstico local con doctor», dice que `doctor` se compone en el cliente, sin RPC nuevo y sin arrancar un daemon. ¿`doctor` lo lee por su cuenta? | **Sí** (D1). Una sola función, en la biblioteca que comparten daemon y clientes. `doctor` la llama en el cliente; el daemon, para el proyecto y la sesión |
| P2 | ¿Se dice aunque no esté probado que la protección cause el `ENOENT`? | **Sí, como «causa probable»** (D4). La tarea 1.1 lo reproduce antes de escribir código. Si no se reproduce, el cambio vuelve a diseño |
| P3 | ¿Avisar al abrir el proyecto en cada arranque, mientras dure la situación? | **Sí**, una vez por proyecto y arranque. Se calla sola cuando la persona permite el ejecutable o mueve el proyecto |
| P4 | ¿Un gesto que abra Seguridad de Windows en la página del ajuste? | **Sí, solo abrir**, si existe una forma documentada (por medir). Abrir una página no cambia nada |
