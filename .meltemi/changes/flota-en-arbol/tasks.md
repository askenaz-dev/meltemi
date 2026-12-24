# Tasks — flota-en-arbol

Un commit atómico por tarea, con referencia `(flota-en-arbol N.M)` y sin trailers de
co-autoría. Cada grupo se puede fusionar y publicar por separado; el 1 va primero.

## 1. Contrato y daemon

- [x] 1.1 `label` opcional en `[[fleet.profile]]` y en el almacén gestionado, escrito
  con el serializador de TOML (design D4). Pruebas: comillas, barra inversa y emoji
  sobreviven a la recarga; un salto de línea se rehúsa; un perfil sin `label` se
  llama como su identificador
- [x] 1.2 Derivación del identificador en un solo sitio (D4), con una tabla de casos:
  «Test», «Cuenta del trabajo», «Ñandú 2», solo símbolos, 80 caracteres, ocupado por
  un agente, ocupado por otro perfil, `con` y `com1`. Corre en las tres plataformas
- [x] 1.3 `subscription/link` con `label`, `name` opcional y `dryRun`; la respuesta
  dice el identificador y si reutiliza una carpeta (D4). Esquema y casos de
  conformidad; un e2e comprueba que la consulta no crea carpeta ni perfil
- [x] 1.4 `subscription/rename`, solo sobre el almacén gestionado (D4). Esquema,
  conformidad y e2e: el identificador y la carpeta no cambian
- [x] 1.5 `data.subscriptionRefused` con `reason` y `field` en el error 2005 (D5).
  Un caso de conformidad por motivo; el detalle y el remedio en prosa se conservan
- [x] 1.6 `fleet/list` con `origin` en cada perfil y el nombre libre como nombre
  visible; `session/list` con `profileLabel` (D8, D10). Conformidad; una prueba con
  un perfil declarado por un proyecto; un cliente anterior sigue leyendo la respuesta
- [x] 1.7 La spec viva dice que vincular sin variable declarada rehúsa, y el código
  acepta la que indica el cliente (`server.rs:3032-3041`). Los escenarios del delta
  quedan enlazados a sus pruebas

## 2. Escritorio

- [x] 2.1 Módulo puro `fleet-tree.ts`, que sustituye a `fleet-groups.ts`: nodos, la
  predeterminada, el grupo «Sin instalar», las huérfanas y el orden (D1, D3, D6).
  Pruebas con `node --test`, incluido el catálogo sin ningún agente instalado
- [x] 2.2 Módulo puro del recorrido con teclado de un `treegrid` (D1): una prueba por
  tecla, y las filas plegadas no reciben el foco
- [x] 2.3 `Fleet.svelte` como `treegrid`: roles, nivel, posición y `aria-expanded`;
  una sola parada de tabulador; lo plegado se guarda en las preferencias
  (`desktop/src/uistate.rs`). Prueba de navegador sobre un daemon simulado
- [x] 2.4 Diálogo «Nueva configuración»: nombre libre, identificador en vivo con
  `dryRun`, error junto al campo con `aria-describedby`, botón que no nace
  desactivado y texto que se conserva (D4, D5). Pruebas de módulo y de navegador
- [x] 2.5 Panel de un agente: la frase, las capas, el nivel y «Detalle técnico» con
  rutas que se cortan en sus separadores; el remedio y la nota legal fuera del
  pliegue (D7). Prueba de navegador a 268 px con una ruta de Windows
- [x] 2.6 Panel de una configuración con sus secciones (D8), «Cambiar nombre» y
  «Quitar» con confirmación; una que no creó Meltemi nombra su archivo
- [x] 2.7 Una sola palabra (D2): Flota, compositor, sesiones, consumo, carrera y
  Ajustes, en español y en inglés. Prueba en `desktop/tests/scenarios_shell.rs` que
  lee los dos catálogos y falla con las palabras viejas, con su lista de excepciones
- [x] 2.8 Estados vacíos (Pantallas 6) y la fila que invita a añadir. Prueba de
  navegador de cada uno

## 3. TUI, CLI y Android

- [x] 3.1 TUI: la Flota como árbol en texto, la línea «sin instalar» con su tecla en
  el pie y el gemelo ASCII de las ramas (D9). Pruebas de render en los dos idiomas
- [x] 3.2 TUI: la paleta captura `<agente> <nombre libre>`, muestra el identificador
  antes de confirmar y gana `rename`; el rehúso se dice por su motivo (D5, D9)
- [x] 3.3 CLI: `link` con nombre libre, `--id` y `--dry-run`; `rename`; `fleet`
  agrupado; ayuda y referencia regenerada. Pruebas de gramática y de salida
- [x] 3.4 Android: `Mobile.svelte` muestra el nombre de la configuración en la
  cabecera de la sesión y en cada permiso (D10). Prueba en
  `desktop/tests/scenarios_mobile.rs`; la prueba de los cuatro destinos sigue verde
- [x] 3.5 Matriz de paridad (`docs/paridad-nucleo.md`) con `subscription/rename` y la
  consulta sin efecto, en las tres superficies

## 4. Documentación

- [x] 4.1 `docs/agentes.md` y `docs/es/agentes.md`: el árbol, el nombre libre y el
  identificador, con la palabra «configuración»; `docs/referencia-cli.md` y su par;
  `docs/ux/design-system.md`, con el patrón del árbol y el detalle técnico
- [ ] 4.2 `docs/plan-de-cambios.md`: este cambio, y `flota-ampliada` como viable tras él
  — **sin hacer**: varias changes en curso tocan ese archivo a la vez y lo actualiza
  quien las coordina, al fusionarlas; la implementación de esta no lo toca

## 5. Cierre

- [ ] 5.1 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados — **sin cerrar**: los gates de CI se corrieron en el árbol
  final (2026-12-24, Windows); `validate` y `verify` son comandos del método y
  quedan para el cierre, con un daemon aislado
- [ ] 5.2 Con la instalación real: crear «Test» en Claude Code desde el escritorio,
  verlo bajo su agente en la TUI y en `meltemi fleet`, renombrarlo, abrir una sesión
  con él y quitarlo. La sesión muestra el nombre en el escritorio y en el teléfono.
  Nota en `docs/qa/` — **sin hacer**: pide la instalación real, un CLI de agente con
  sesión iniciada, una persona y un teléfono
- [ ] 5.3 Recorrer el árbol solo con teclado, y con NVDA en Windows y VoiceOver en
  macOS: nivel, posición y plegado se anuncian. Tema claro y oscuro, 1024 y 1280 px.
  Lo que falle se corrige con su prueba. Nota en `docs/qa/` — **sin hacer**: pide
  una persona con NVDA en Windows y con VoiceOver en macOS. El recorrido con
  teclado y los dos temas están en la prueba de navegador y en las capturas; el
  lector de pantalla no se probó
