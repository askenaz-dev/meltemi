# Tasks — sesion-a-medida

Un commit atómico por tarea, con referencia `(sesion-a-medida N.M)` y sin trailers de
co-autoría. Cada grupo se puede fusionar y publicar por separado. El 1 va primero. El
4 necesita `conversacion-que-continua`, y la pestaña del 6, `paneles-a-un-gesto`. El 5
solo existe si el mantenedor decide P1 por la salida (a).

## 1. Medir antes de prometer

Con el CLI real de Claude y la sesión que el mantenedor ya tiene iniciada. Cada
resultado, con versión y fecha, en `docs/conformidad-manual.md`.

- [ ] 1.1 La forma de `mcp_servers`, `skills` y `plugins` en el primer evento, y con
  qué nombre se anuncia una skill que llega en un plugin. El guion del proveedor
  simulado lo imita (design D5)
- [ ] 1.2 `--strict-mcp-config` junto a la lista de Meltemi: el canal de permisos
  sigue contestando; qué pasa con los servidores de un plugin y con el de Diagrams de
  un perfil. Si el canal se pierde, el interruptor no se ofrece (D4)
- [ ] 1.3 `--plugin-dir`: qué estructura mínima acepta y si anuncia sus skills. Y si
  existe una vía oficial para apagar una sola skill (D7)
- [ ] 1.4 `--resume` con otra `--mcp-config`, otra `--plugin-dir` y otro `--model`:
  el primer evento del tramo anuncia lo nuevo (D6)
- [ ] 1.5 Las carpetas de skills que documenta cada proveedor, con fecha y fuente,
  como datos del registro. Lo que no se verifique no se lista (D7)

## 2. Lo que el agente anuncia

- [ ] 2.1 El adaptador reenvía servidores con su estado, skills y plugins, acotados
  y saneados; un evento sin esos campos no inventa nada (D5). Pruebas con el
  proveedor simulado, incluida la de un agente que anuncia de más
- [ ] 2.2 Evento `agent_announced` y `session/equipment` en lectura, con el origen y
  el estado de cada pieza (D1, D10). Casos de conformidad en `proto/`

## 3. Servidores por sesión

- [ ] 3.1 `mcpServers` en `session/start`: partida desde la configuración, nombres
  desconocidos rehusados con los válidos, los de Meltemi fijos (D2). e2e con el
  agente simulado
- [ ] 3.2 Aceptación de lo que declara el proyecto: huella del contenido, almacén
  fuera del repositorio, `mcp/list`, `mcp/accept` y `mcp/forget`; sin aceptar no pisa
  al del usuario; un carril hereda la de su proyecto (D3). Pruebas en las tres
  plataformas
- [ ] 3.3 `agentMcp` y la capacidad que anuncia el adaptador; sin anuncio, el daemon
  rehúsa (D4). e2e con el proveedor simulado
- [ ] 3.4 `session_equipped` al abrir cada tramo (D1). Una prueba busca un valor de
  entorno de prueba en el registro y en el índice, y no lo encuentra
- [ ] 3.5 Revisión independiente: otra sesión, sin ver este razonamiento, ataca la
  aceptación —un servidor que cambia tras aceptarse, una huella que omite un campo,
  un nombre que pisa al del usuario, la carrera entre mirar y aceptar— y la fuga de
  valores de entorno. Cada hallazgo, con su prueba, antes del grupo 6

## 4. Al retomar

- [ ] 4.1 `session/set-equipment` guarda lo elegido en el índice y en el registro y
  contesta cuándo rige; el índice se reconstruye desde el registro (D1, D6). e2e
- [ ] 4.2 El tramo que continúa arranca con lo elegido; un servidor que ya no está
  declarado se deja fuera, se registra y avisa (D1, D2). e2e de pausa y retomar
- [ ] 4.3 `model` y `effort` para el tramo nuevo en `session/direct`, por bandera
  donde el agente los toma al lanzarse (D6, D9). e2e

## 5. Skills, solo con la salida (a)

- [ ] 5.1 `skills/list`: carpetas del registro y las de `[skills] folders` del
  usuario; solo nombre y descripción; un proyecto no nombra carpetas (D7). Pruebas
- [ ] 5.2 El adaptador copia las elegidas al directorio privado y las entrega como
  plugin de la sesión; topes, enlaces que no se siguen, capacidad anunciada (D7).
  Pruebas con carpetas hostiles
- [ ] 5.3 `skills` en `session/start` y en `session/set-equipment`; rehúso con perfil
  de Forge; la skill no anunciada se marca y avisa (D7). e2e con el proveedor simulado
- [ ] 5.4 Enmendar el delta `agent-harness` de `la-familia-como-plataforma` y la
  propuesta `un-solo-dueno-del-harness`: una skill llega por un perfil o, sin perfil,
  por elección de la persona

## 6. Superficies

- [ ] 6.1 Escritorio: la ficha de servidores MCP del compositor y el diálogo de
  aceptación. Pruebas de módulo
- [ ] 6.2 Escritorio: la pestaña «Sesión», primero en lectura y después con sus
  interruptores, la franja de pendientes, «Pausar para aplicar» y «Deshacer»; teclado
  y lector de pantalla. Con (a), la ficha y la sección de skills
- [ ] 6.3 TUI: las listas al arrancar, la lectura en la sesión, `:equip`, `:mcp` y
  `:skills`
- [ ] 6.4 CLI: `--mcp`, `--agent-mcp`, `--skill`, `equip`, `mcp` y `skills`; ayuda y
  referencia generada
- [ ] 6.5 Android: la hoja «Sesión» de solo lectura; revisar `Mobile.svelte` por cada
  store compartido que cambió
- [ ] 6.6 Pruebas de navegador de escritorio y Android sobre un daemon simulado

## 7. Cierre

- [ ] 7.1 `docs/sesion-libre.md`, `docs/agentes.md`, `docs/harness.md` y
  `docs/faq.md`, en sus dos idiomas; design system; catálogo de mensajes en español e
  inglés; `docs/plan-de-cambios.md` retira `mcp-a-la-vista`
- [ ] 7.2 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados
- [ ] 7.3 Con una sesión real: un servidor apagado no está entre los que el agente
  anuncia; un repositorio de prueba no arranca su servidor hasta aceptarlo; cambiar
  los servidores, pausar y retomar los aplica; y, con (a), una skill de la carpeta
  predeterminada llega a una configuración con carpeta propia. Nota en `docs/qa/`
