# Tasks — herramientas-internas-del-agente

Un commit atómico por tarea, con referencia `(herramientas-internas-del-agente N.M)`
y sin trailers de co-autoría. Cada grupo se puede fusionar y publicar por separado.
El 5 no se abre hasta cerrar el 4: hasta entonces nada deja de preguntar.

## 1. Medir antes de prometer

Nota de la medida: `docs/qa/2026-12-24-herramientas-internas-medida.md`.

- [x] 1.1 Con el CLI real de Claude, anotando su versión: qué herramientas piden
  permiso sin nombrar comando ni ruta. Para cada candidata, la petición tal como
  llega al proxy y lo que el proceso toca mientras corre (archivos, procesos,
  conexiones). Tabla en `docs/qa/`; solo entra en la lista la que cumple D1 entera
  (design D1, D6)
- [x] 1.2 Un servidor MCP de prueba declara una herramienta llamada `ToolSearch`,
  y un subagente usa la del CLI: con qué nombre llega cada una al gancho. Si la de
  MCP llega con el nombre a secas, el cambio vuelve a diseño (D2, D5)
- [ ] 1.3 Con el CLI real de Codex: ninguna herramienta interna llega como
  aprobación. En la misma nota (D6). **No corrido el 2026-12-24**: el CLI de Codex
  instalado es el 0.77.0 y el adaptador admite desde el 0.156.1; la nota lo dice

## 2. Motor y contrato

- [x] 2.1 Los hechos de la petición leen la marca `_meta.meltemi.internal`, y
  `decide` la concede en su paso, con procedencia `internal` (D3, D4). Pruebas de la
  tabla entera de D4 en `core/meltemid/tests/governance.rs`
- [x] 2.2 La sesión sabe por el catálogo si su piloto es un adaptador de Meltemi;
  la marca de cualquier otro agente pregunta (D2). e2e con el agente simulado
  marcándose a sí mismo
- [x] 2.3 `[permissions] internal-tools = "ask"`, en el archivo del usuario o en el
  del proyecto (D4), con pruebas de los dos y de un valor desconocido
- [x] 2.4 Contrato: `internal` en la entrada de la cola de pendientes. Esquema
  `proto/schemas/v1/permission.schema.json` y casos de conformidad, incluido el de
  un daemon que no conoce el campo

## 3. Superficies

- [x] 3.1 Escritorio: la procedencia en la fila de la herramienta, los dos textos
  del menú de autonomía y la pregunta en «Pregunta todo» (design, Pantallas), con
  pruebas de módulo y los dos idiomas
- [x] 3.2 Android: lo mismo en la conversación y en la petición de
  `Mobile.svelte`; delta de `mobile-companion`
- [x] 3.3 TUI: la bandeja y la conversación lo dicen, con gemelo ASCII
- [x] 3.4 CLI: la línea de `meltemi rules`, la marca en `meltemi permissions`, ayuda y
  referencia regenerada
- [x] 3.5 Pruebas de navegador de escritorio y Android sobre un daemon simulado
  (`npm run test:decisions-ui`): una interna concedida y una preguntada en manual

## 4. Revisión independiente

- [x] 4.1 Otra sesión, sin ver este diseño, ataca el motor con peticiones hechas a
  mano: la marca con un comando, con una ruta, con una ruta en el contenido, desde
  un agente sin adaptador propio, en manual, bajo un `deny`, en un flujo de postura
  fija y con el interruptor. Y ataca la lista con el CLI real: un nombre igual
  desde MCP, un argumento que no se esperaba. Cada hallazgo, con su prueba. Nota en
  `docs/qa/2026-12-24-herramientas-internas-revision.md`; sus 33 sondas quedan en
  `core/meltemid/tests/internal_tools_review.rs`

## 5. El adaptador afirma

- [x] 5.1 La lista cerrada en el adaptador de Claude, con lo que aprobaron 1.1 y
  4.1, y la marca en la petición (D2, D3). Una prueba fija la lista y cita su nota
- [x] 5.2 El proveedor simulado usa una herramienta de la lista y una desconocida:
  el e2e cuenta cero peticiones a la persona y una
- [x] 5.3 El adaptador de Codex no marca nada, con la prueba que lo fija (D6)

## 6. Cierre

- [x] 6.1 Documentación en español e inglés: `docs/sesion-libre.md`,
  `docs/agentes.md` (la lista por adaptador y versión medida) y sus pares en
  `docs/es/`; la tabla de configuración; el design system; `docs/plan-de-cambios.md`
  (el plan de cambios lo lleva quien coordina el backlog y no se tocó aquí)
- [x] 6.2 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados. El 2026-12-24: 149 binarios y 1940 pruebas en Windows,
  `validate` limpio y `verify` con 43 de 43
- [x] 6.3 Con el CLI real de Claude, las tres instrucciones del smoke del 19 de
  diciembre: `ToolSearch` no pregunta en «Según tus reglas», pregunta en «Pregunta
  todo», y el registro dice `internal`. Nota en
  `docs/qa/2026-12-24-herramientas-internas-smoke.md`: de 4 decisiones a 3
