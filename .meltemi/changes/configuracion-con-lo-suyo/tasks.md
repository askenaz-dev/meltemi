# Tasks — configuracion-con-lo-suyo

Un commit atómico por tarea, con referencia `(configuracion-con-lo-suyo N.M)` y sin
trailers de co-autoría. Cada grupo se puede fusionar y publicar por separado. El 1 va
primero; el 4 no llega a ninguna superficie sin su 4.4; el 5 necesita el árbol de
`flota-en-arbol`.

## 1. Medir antes de prometer

- [ ] 1.1 Con el CLI real de Claude y el mantenedor presente, porque toca una cuenta
  y una clave: qué anuncia `apiKeySource` con la sesión iniciada, con una clave en
  `ANTHROPIC_API_KEY`, con una clave que guarda el CLI y con `apiKeyHelper`; si el
  modo de sesión sin `--bare` usa cada una; y si la primera petición sale antes del
  rehúso. Nota con versión y fecha en `docs/conformidad-manual.md`. Lo que no se
  confirme sale del grupo 4 (design D5, D6)
- [ ] 1.2 Con el CLI real: una carpeta propia en `CLAUDE_CONFIG_DIR` lee su
  `CLAUDE.md` y nada de la predeterminada, leído en `memory_paths`; lo mismo para
  Codex con `CODEX_HOME`. `context-targets.toml` gana la fecha y la fuente (D2)
- [ ] 1.3 Una prueba que reproduce el defecto de resolución con dos agentes y una
  regla del mismo nombre, y la corrección: filtrar antes de resolver (D1)

## 2. Harness por configuración

- [ ] 2.1 El ámbito usuario × configuración: directorio, identificadores conocidos
  desde la flota del usuario, desconocidos listados, y el directorio de un proyecto
  que no rige (D1). Pruebas de la precedencia entera en las tres plataformas
- [ ] 2.2 La frontera: una prueba que intenta llevar una regla de configuración a un
  archivo del repositorio y falla (D1)
- [ ] 2.3 El destino se resuelve con el entorno de lanzamiento; consentimiento por
  destino en `harness-consent.toml`; verbo `harness/deliver` (D2). Pruebas con
  carpetas temporales, incluido el contenido ajeno al bloque que se conserva
- [ ] 2.4 El bloque se pone al día al arrancar y al retomar; eventos
  `harness_delivered` y `harness_not_delivered` (D3). e2e con el agente simulado:
  llega la regla nueva, sin consentimiento no se escribe, el repositorio no cambia
- [ ] 2.5 `harness/effective` acepta `configuration` y responde la capa nueva y el
  estado del destino (D7), con casos de conformidad en `proto/`

## 3. Valores por defecto

- [ ] 3.1 El almacén conserva modelo, esfuerzo, autonomía, `mcp-off`, perfil de
  Forge, acceso y variable; un almacén anterior se lee igual (D4). Prueba de ida y
  vuelta
- [ ] 3.2 `subscription/set` y los campos nuevos de `fleet/list`, con sus rehúsos:
  `full`, nombre de variable inválido y configuración escrita a mano (D4, D7). Casos
  de conformidad
- [ ] 3.3 La sesión hereda autonomía, `mcp-off` y perfil de Forge; el registro dice
  el origen; continuar una conversación no hereda (D4). e2e
- [ ] 3.4 La frontera de usuario: los campos declarados en un proyecto se ignoran
  con diagnóstico, y un perfil de proyecto no reemplaza una configuración del
  usuario (D4). Pruebas

## 4. Acceso declarado

- [ ] 4.1 Registro: `accesses`, `api-key-var`, `key-login-hint` y la nota legal de
  D6. La prueba del registro lo cubre
- [ ] 4.2 Daemon: el acceso y la variable viajan en la resolución; una variable sin
  definir rehúsa antes de lanzar; la variable del proveedor no llega a una
  configuración de cuenta; `agent_resolved` lleva el acceso (D5, D6). Pruebas con el
  proveedor simulado, incluida la que busca el valor de prueba en el registro de la
  sesión, en el del daemon y en la carpeta privada del adaptador
- [ ] 4.3 Adaptador: la guarda compara lo declarado con lo anunciado; rehúso
  `provider_surface_not_api_key`; el nombre de la fuente se acota (D5). Una prueba
  por fila de la tabla; el proveedor simulado anuncia cada fuente
- [ ] 4.4 Revisión independiente: otra sesión, sin ver este razonamiento, ataca la
  fuga del valor, un proyecto que declara acceso o entorno, un nombre de variable
  hostil, un rehúso que repite lo escrito y la guarda esquivada. Cada hallazgo, con
  su prueba, antes del grupo 5

## 5. Superficies

- [ ] 5.1 Escritorio: el detalle del nodo —acceso, carpeta, harness con su destino y
  valores por defecto— y «Permitir y escribir». Pruebas de módulo
- [ ] 5.2 Escritorio: «Cómo entra esta configuración» con sus errores junto al campo;
  «cobra por uso» en la fila, la ficha y el compositor; las fichas heredadas con su
  origen
- [ ] 5.3 TUI: la fila, el detalle, `:configure` y `:harness <agente> <configuración>`
- [ ] 5.4 CLI: `configure`, `harness --configuration`, `--deliver` y `--consent`, el
  acceso en `fleet` y la línea de stderr al arrancar; ayuda y referencia generada
- [ ] 5.5 Android: «cobra por uso» en la cabecera de la sesión y en la petición;
  revisar `Mobile.svelte` por cada store compartido que cambió
- [ ] 5.6 Pruebas de navegador de escritorio y Android sobre un daemon simulado

## 6. Cierre

- [ ] 6.1 `docs/harness.md`, `docs/agentes.md` y `docs/sesion-libre.md`, en sus dos
  idiomas; `.meltemi/rumbo/structure.md` con los cinco ámbitos (P3); design system;
  catálogo de mensajes en español e inglés; `docs/plan-de-cambios.md`
- [ ] 6.2 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados
- [ ] 6.3 Con una sesión real y el mantenedor: una cuenta vinculada recibe una regla
  propia y el agente la cita; una configuración de clave corre y la pantalla dice
  «cobra por uso»; una de cuenta con la variable de clave en el entorno corre con la
  sesión iniciada. Nota en `docs/qa/`
