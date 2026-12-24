# Design — sesion-a-medida

Maqueta: `docs/ux/mockups/meltemi-completo.html`.

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

La P1 revierte una decisión escrita del mantenedor del 11 de diciembre. Se aplica la
opción (a) y queda marcada como pendiente de su firma expresa, que es gate de archivo
de esta change.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿El IDE deja elegir skills por sesión? El D3 de `la-familia-como-plataforma` (11 de diciembre) dice que llegan solo por un perfil de Forge | **(a) Sí**: entre las que ya están en disco, solo en sesiones sin perfil, y sin crear ni guardar ninguna (D7). El IDE queda completo sin Forge. Con **(b)** queda lo que dice D8 |
| P2 | Para (a), ¿Meltemi lee el nombre y la descripción de las skills en las carpetas que el agente documenta, incluida la de una configuración con carpeta propia? `fleet-catalog` dice que esa carpeta no se lee ni se lista | **Sí**, solo los `SKILL.md` de esas carpetas; nunca ajustes, credenciales ni conversaciones (D7) |
| P3 | ¿Un servidor MCP que declara el proyecto espera a que la persona lo acepte? Cambia el escenario vivo «Servidor declarado una vez» de `mcp-passthrough` | **Sí.** Hoy un repositorio clonado hace que arranque un comando sin que nadie lo vea (D3) |
| P4 | ¿Los servidores que el agente trae en su propia configuración siguen entrando por defecto? | **Sí, como hoy**, pero a la vista y con un interruptor por sesión para dejarlos fuera (D4) |

## D1 — La sesión hereda, y lo que elige se guarda con la conversación

Lo que una sesión lleva además de su agente y su autonomía es: servidores MCP, si
entran los del agente, skills añadidas, modelo y esfuerzo. En el contrato se llama
`equipment`. Cada valor sale, en este orden, de lo que la persona eligió para la
conversación, de lo que su configuración declara por defecto
(`configuracion-con-lo-suyo` D4) y, si no hay nada, de lo de hoy.

- `session/start` lo acepta. `session/direct` sobre una conversación en pausa
  también: es la puerta que dejó `conversacion-que-continua` (D8).
- `session/set-equipment` lo guarda para la conversación sin enviar nada, y contesta
  cuándo rige cada cambio. `session/equipment` lo lee, con el origen y el estado de
  cada pieza.
- Se escribe en el índice y en el registro: `session_equipped` al abrir cada tramo,
  con nombres, orígenes y huellas; nunca valores de entorno. `equipment_changed`
  cuando la persona cambia algo.

`conversacion-que-continua` hace que un tramo retomado reciba los servidores
declarados; hoy no recibe ninguno (`server.rs:2925`). Este cambio hace que reciba los
elegidos. Los flujos del método y el despacho siguen con los valores de la
configuración: elegir ahí queda fuera.

**Alternativa descartada**: guardar lo pendiente en la interfaz y enviarlo al
retomar. Quien retomara desde el terminal o el teléfono arrancaría con otra cosa.

## D2 — Servidores MCP: una lista con origen y un interruptor

| Origen, en pantalla | De dónde sale | Interruptor |
|---|---|---|
| «tuyo» | `[[mcp.servers]]` del `config.toml` del usuario | sí |
| «de este proyecto» | el `.meltemi/config.toml` del repositorio | sí, una vez aceptado (D3) |
| «de Meltemi» | los que añade el daemon: el de Diagrams de un perfil de Forge (`acp.rs:217-219`), las herramientas del coordinador (`free_session.rs:202-208`) y el canal de permisos del adaptador | no, con su razón |
| «del agente» | la configuración propia del CLI; se conocen cuando los anuncia | todos a la vez (D4) |

El punto de partida son los «tuyos» menos los que la configuración no entrega, más
los del proyecto ya aceptados. La sesión manda la lista de nombres que quiere. Un
nombre que no existe, o uno sin aceptar, se rehúsa con los válidos y con cómo
aceptarlo. Nada se quita en silencio. Lo que el agente no admite por su transporte
se dice como hoy (`mcp.rs:16-21`, evento `mcp_not_delivered`).

Al retomar, un servidor elegido que ya no está declarado se deja fuera, avisa y
queda en el registro. La conversación continúa.

## D3 — Lo que declara un proyecto espera a ser aceptado

Un servidor de `.meltemi/config.toml` llega con un `git clone` y hoy se entrega a la
primera sesión (`config.rs:684-724`, `free_session.rs:201`). Pasa a esperar:

- **Se acepta su contenido**: nombre, transporte, comando, argumentos, nombres de
  variables y dirección. Si cambia, es otro servidor y vuelve a esperar, con aviso.
- **Se acepta lo que se vio.** `mcp/accept` lleva la huella mostrada; si el archivo
  cambió entre mirar y aceptar, se rehúsa.
- **La aceptación vive fuera del repositorio**, en la carpeta de configuración del
  usuario, ligada a la carpeta del proyecto. Un carril hereda la de su proyecto.
- **Sin aceptar no existe para la sesión.** Tampoco pisa a uno «tuyo» con el mismo
  nombre, que sigue entrando.
- **No impide trabajar.** La sesión arranca sin él y lo dice.

Es el patrón de `reglas-de-un-repositorio-ajeno` para las reglas `allow`, aplicado a
otra cosa que el repositorio trae y que ejecuta. Quien actualice verá una vez, por
proyecto, sus propios servidores como «sin aceptar».

## D4 — Los servidores propios del agente

El CLI carga además los servidores de su propia configuración. Meltemi no lee esos
archivos. Los conoce cuando el agente los anuncia (D5), y la pestaña los muestra
como «del agente». La sesión puede pedir «Solo los de esta lista»: el adaptador
añade `--strict-mcp-config`, que según la ayuda del CLI ignora toda otra
configuración de MCP. El canal de permisos viaja en la misma lista que Meltemi
entrega (`claude/mod.rs:449-476`), así que no debería perderse; se mide antes de
ofrecer el interruptor. Solo se ofrece donde el adaptador anuncia que sabe hacerlo.

## D5 — Lo que el agente anuncia es lo que la pestaña cuenta

El primer evento del CLI de Claude trae `mcp_servers` con nombre y estado, `skills` y
`plugins` (`claude/wire.rs:297-303`, observado con 2.1.167). El adaptador lo reenvía
en la misma actualización donde ya manda la credencial y el modelo
(`claude/surface.rs:108-121`), y el daemon escribe `agent_announced`.

Es texto del agente: hasta 200 nombres de 120 caracteres, el resto se cuenta, y se
sanea como en el aprobador. Llega tras el primer mensaje, porque ese CLI no dice nada
antes; hasta entonces la pestaña lo dice. De un agente que no anuncia nada se muestra
lo entregado, con «el agente no informa de su estado».

El estado es el del arranque. No hay vigilancia posterior.

## D6 — Cada ajuste dice cuándo rige

| Ajuste | Con la sesión viva | Cómo llega |
|---|---|---|
| Autonomía | Desde la siguiente petición | `session/set-autonomy`, que existe |
| Modelo y esfuerzo | En el siguiente turno, si el agente los anuncia; si no, al retomar | `session/set-config-option`, que existe; al retomar, banderas de lanzamiento |
| Servidores MCP y «Solo los de esta lista» | Al retomar | D9 |
| Skills añadidas | Al retomar | D9 |
| Reglas del harness | Al retomar: el agente las lee al arrancar | `configuracion-con-lo-suyo` D3 |
| Perfil de Forge | No se cambia | Se fija al crear |
| Agente y configuración | No se cambian | Otra conversación: `bifurcar-y-traspasar` |

«Al retomar» es el tramo siguiente de `conversacion-que-continua`: solo escribir
retoma. Con la sesión viva, la pestaña ofrece «Pausar para aplicar», que es su
«Pausar»; lo siguiente que la persona escriba arranca con lo nuevo. Nada se reinicia
solo. Si el agente no puede cargar la conversación, la pestaña dice que aplicar
significa continuar con un informe.

## D7 — Skills, salida (a): elegir entre lo que ya está en disco

**Qué hay en disco.** El registro declara, por agente y con fecha y fuente, dónde
documenta su proveedor las skills: una carpeta del proyecto y una de la carpeta de la
configuración. Esas **las carga el agente** por su cuenta; Meltemi las lista como
previsión y no las entrega. **Se pueden añadir** las de la carpeta predeterminada del
agente, cuando la sesión corre con otra configuración, y las de las carpetas que la
persona nombre en `[skills] folders` de su `config.toml`. Un proyecto no nombra
carpetas.

**Qué lee Meltemi** (P2): los nombres de esas carpetas y, de cada `SKILL.md`, `name`
y `description`, acotada a 300 caracteres. Nada más antes de entregar.

**Cómo se entregan.** El daemon pasa al adaptador el nombre y la ruta de cada skill
elegida. El adaptador copia cada carpeta al directorio privado de la sesión, como un
plugin, y lo nombra con `--plugin-dir`, que la ayuda del CLI describe como «for this
session only» y que el adaptador ya usa para Forge (`claude/mod.rs:879-882`). Se
copia para que lo entregado quede fijo y el registro pueda decir nombre, origen y
huella. Topes: 20 skills, 200 archivos y 5 MB por skill; no se siguen enlaces que
salen de la carpeta.

**Cómo se confirma.** Con lo que el CLI anuncia (D5): el plugin en `plugins`, como
ya se comprueba el de Forge (`claude/mod.rs:849-866`), y cada skill en `skills`. Una
que falta se marca «no se cargó» y avisa. No es un rehúso: el turno ya corre.

**Un dueño por sesión.** Con perfil de Forge, las skills las fija el perfil y la
sesión no añade ninguna. Sin perfil, las elige la persona. Hooks y agentes
especialistas siguen llegando solo por un perfil.

**Alternativa descartada**: copiar las skills a la carpeta de la configuración.
Quedarían instaladas después de la sesión, en una carpeta que es del CLI.
**Alternativa descartada**: una carpeta de skills propia de Meltemi. Son los
`harness-skills` que el mantenedor retiró. **Alternativa descartada**: enlaces en vez
de copia. En Windows piden privilegios, y lo entregado cambiaría a mitad de sesión.

## D8 — Si el mantenedor elige (b)

Queda D5: la pestaña «Sesión» lista las skills que el agente anunció, sin
interruptores, con «Las skills de esta sesión las decide el agente. Para elegirlas,
usa un perfil de Forge.» Desaparecen la ficha «Skills» del compositor, `skills` en el
contrato, la lectura de carpetas (P2 no aplica) y el grupo 5 de las tareas. Una
configuración con carpeta propia sigue sin ver las skills de la predeterminada, y el
nodo de la flota lo sigue diciendo.

## D9 — Cómo se entrega cada cosa

Leído en `claude --help` 2.1.336 y `codex --help` 0.77.0. Nada se ejecutó contra una
cuenta.

| Qué | Claude Code | Otros agentes ACP |
|---|---|---|
| Servidores elegidos | `--mcp-config`, que el adaptador ya escribe (`claude/wire.rs:176-189`) | `mcpServers` de ACP, como hoy |
| Solo los de la lista | `--strict-mcp-config` | no se ofrece |
| Skills añadidas | `--plugin-dir` | no se ofrece |
| Modelo y esfuerzo al retomar | `--model`, `--effort` | la opción que el agente anuncie |
| Lo que cargó | su primer evento | lo que anuncie; si nada, se dice |

No se usan: `claude mcp add` y `remove`, que escriben la configuración del CLI;
`--bare` y `--safe-mode`, cuya ayuda dice que apagan los hooks, y la compuerta de
permisos es uno; `--disable-slash-commands`, que apaga todas las skills y los
comandos. La ayuda no trae bandera para encender o apagar una sola skill.

La ayuda de Codex trae `-c clave=valor`, `--enable` y `--disable`, y ninguna bandera
de skills. Sus servidores MCP son de `codex-reanudar-y-mcp`; hasta entonces la
pestaña dice qué no se le entrega y por qué.

## D10 — Contrato

- `session/start` y `session/direct`: `mcpServers`, `agentMcp`, `skills`, y en
  `session/direct`, `model` y `effort` para el tramo nuevo. Aditivos.
- `session/equipment` y `session/set-equipment` (D1).
- `mcp/list`: servidores con origen, transporte, comando como se declaró, nombres de
  sus variables, si está aceptado y su huella. `mcp/accept` y `mcp/forget` (D3).
- `skills/list`: nombre, descripción, origen, quién la carga y por qué no se puede
  añadir, cuando no se puede.
- Eventos: `session_equipped`, `equipment_changed`, `agent_announced`.
- El adaptador anuncia por capacidad qué sabe hacer, como ya hace con el perfil de
  Forge (`acp.rs:387-389`). Sin anuncio, la superficie no ofrece el control.

## Pantallas

**Compositor de «Nueva sesión».** Dos fichas: «MCP · 2 de 3» y «Skills · 4».

Menú «Servidores MCP de esta sesión», por grupos. «Tuyos»: interruptor, nombre y
«local» o «remoto». «De este proyecto»: igual; uno sin aceptar dice «sin aceptar» y
ofrece «Revisar…». «De Meltemi», sin interruptor: «meltemi-diagrams · lo pide el
perfil de Forge». Al pie: «Tu agente también trae los servidores de su propia
configuración.» y el interruptor «Solo los de esta lista».

Diálogo «Este proyecto declara un servidor MCP»: «Al arrancar una sesión, el agente
ejecutará en tu equipo:», el comando entero, «Recibirá de tu entorno: `PGPASSWORD`» y
«Viene de `.meltemi/config.toml`, que llegó con el repositorio.» Si aplica:
«Sustituye a tu servidor "github" en este proyecto.» Botones «Aceptar y encender» y
«Ahora no».

Menú «Skills de esta sesión». «Las carga el agente», sin interruptor: «revisar-pr ·
del proyecto», «dataviz · de esta configuración». «Puedes añadir», con interruptor:
«ui-ux-pro-max · de tu carpeta predeterminada». Al pie: «Más las que el agente tenga
por plugins: se verán al arrancar.» Con perfil: «Esta sesión lleva el perfil
"equipo-ide". Sus skills las fija el perfil.» Sin vía oficial: «Este agente no ofrece
una forma de elegir skills por sesión.» Sin nada que añadir: «No hay skills en disco
para añadir. Nombra carpetas en `[skills] folders` de tu `config.toml`.»

**Pestaña «Sesión»** (el panel y su menú son de `paneles-a-un-gesto`). Arriba: «Lo
que cambies aquí vale para esta conversación.» Secciones, en este orden:

1. **Con qué corre.** «Agente», con su versión. «Configuración»: «Trabajo ·
   Cuenta» o «Consola · Clave de API · cobra por uso». Bajo las dos: «No se
   cambian en una conversación abierta.» «Modelo» y «Esfuerzo», con su control o con
   «Rige al retomar». «Autonomía», con «Rige desde la siguiente petición».
2. **Servidores MCP · 2 de 3.** Cada fila: interruptor, nombre, origen y estado:
   «conectado», «no conectó», «entregado · el agente no informa de su estado»,
   «apagado», «sin aceptar» o «del agente · conectado». Al pie, «Solo los de esta
   lista».
3. **Skills · 4.** Cada fila: nombre, origen —«del proyecto», «de esta
   configuración», «añadida a esta sesión», «del perfil equipo-ide», «de un plugin
   del agente»— y «cargada» o «no se cargó».
4. **Perfil de Forge.** Nombre, versión y huella, con «Se fija al crear la
   conversación.» Sin perfil: «Esta sesión corre sin perfil.»
5. **Harness · 5 reglas.** Cada regla con su origen, y «El agente lee las reglas al
   arrancar: un cambio rige al retomar.»
6. Lo que `paneles-a-un-gesto` trae de la cabecera: participantes, variante y
   detalles. No se rediseña aquí.

Antes del primer mensaje: «Se sabrá qué cargó el agente cuando conteste al primer
mensaje.» Con cambios por aplicar, una franja dentro de la pestaña: «2 cambios rigen
al retomar.», «Pausar para aplicar» y «Deshacer». Pulsado con un turno en curso:
«Hay un turno en curso. Espera a que termine o detenlo.» Ya en pausa: «Lo siguiente
que escribas arranca con lo nuevo.» Si el agente no puede cargar: «{agente} no puede
retomar esta conversación: al aplicar, empieza de nuevo con un informe.»

El compositor en pausa, que es de `conversacion-que-continua`, añade a su frase: «Se
retomará con 3 servidores MCP y 2 skills añadidas.»

**Lo que dicen los avisos**: «"github" no conectó al arrancar.» · «La skill
"ui-ux-pro-max" no se cargó.» · «El servidor "postgres-local" ya no está declarado.
La conversación sigue sin él.» · «El proyecto cambió el servidor "postgres-local".
Vuelve a estar sin aceptar.»

**TUI.** Al arrancar una sesión, dos listas con casillas: `[x] github  local  tuyo`
y `[ ] postgres-local  sin aceptar`. En la sesión, una tecla anunciada en el pie abre
«Sesión» con las mismas secciones en texto. La paleta gana `:equip`, `:mcp` y
`:skills`.

**CLI.** `session` y `continue` aceptan `--mcp <a,b>` (o `none`), `--agent-mcp off` y
`--skill <id>`, repetible. `equip <conversación>` imprime con qué corre y, con
banderas, lo cambia y dice cuándo rige. `mcp [raíz]` lista; `mcp accept <nombre>`
muestra el comando y pide confirmación. `skills [raíz] --agent <configuración>` lista.

**Android.** El «+» de la sesión gana la hoja «Sesión», de solo lectura, con las
secciones 1 a 5. No tiene interruptores: aplicar exige relanzar el agente, y
equipar no es monitorear, aprobar, revisar ni dirigir. La autonomía se sigue
cambiando donde ya se cambia.

## Lo que no se verificó

- La forma de `skills` y `plugins` en el primer evento, y con qué nombre se anuncia
  una skill que llega en un plugin.
- Qué estructura mínima acepta `--plugin-dir`.
- Que `--resume` admita otra `--mcp-config`, otra `--plugin-dir` y otro `--model`.
- Que `--strict-mcp-config` conserve el canal de permisos, y qué hace con los
  servidores de un plugin y con el de Diagrams de un perfil.
- Si existe una vía oficial para apagar una sola skill.
- Las carpetas de skills que documenta cada proveedor. No se consultó documentación
  en red; solo la ayuda local.
- Que el agente lance un servidor declarado sin pedir nada a nadie. Se leyó el camino
  de Meltemi, no el del CLI.
- Que una configuración con carpeta propia no vea las skills de la predeterminada.
  Se infiere.
- Si el estado de un servidor cambia después del arranque y el CLI lo dice, y que la
  pestaña quepa en los 320 px mínimos del panel.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Un servidor aceptado cambia por debajo | Se acepta su contenido; un cambio vuelve a esperar y avisa |
| «Solo los de esta lista» deja al agente sin el canal de permisos | Viaja en la misma lista y se mide con el CLI real antes de ofrecerlo; el gancho previo a cada herramienta no viaja por MCP (`claude/mod.rs:417-419`) |
| Dos dueños de las skills | Una sesión tiene uno: el perfil o la persona; cada skill dice su origen |
| Copiar una skill arrastra más de lo esperado | Topes de archivos y tamaño; sin enlaces hacia fuera; el registro guarda nombre, origen y huella |
| La persona apaga un servidor y sigue entrando por la configuración del agente | Los «del agente» se listan con su estado; «Solo los de esta lista» |
| El primer evento cambia de forma | Se lee con tolerancia; si falta, la pestaña dice que el agente no informó |
| Quien actualiza encuentra sus servidores de proyecto sin aceptar | Una vez por proyecto, con aviso y un gesto; las notas lo dicen |

## Entregas

1. Medir con el CLI real. 2. Lo que el agente anuncia y la pestaña «Sesión» en
lectura: sirve a (a) y a (b). 3. Servidores por sesión, aceptación de lo del proyecto
y «Solo los de esta lista» (D2 a D4), con su revisión independiente. 4. Lo elegido, al
retomar (D1, D6), detrás de `conversacion-que-continua`. 5. Skills (D7), solo si P1
es (a). 6. Documentación y una sesión real.
