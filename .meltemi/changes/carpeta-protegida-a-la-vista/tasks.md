# Tasks — carpeta-protegida-a-la-vista

Un commit atómico por tarea, con referencia `(carpeta-protegida-a-la-vista N.M)` y
sin trailers de co-autoría. Los dos grupos se pueden fusionar y publicar por
separado. La 1.1 va antes que cualquier código.

## 1. Medir, leer y decirlo en doctor

- [ ] 1.1 Medir antes de prometer, en Windows, con la protección activa y un
  proyecto en Documentos. (a) Las escrituras del CLI de Claude fallan, con qué
  error, y pasan al permitir su ejecutable a mano. (b) Qué programa señala Windows
  cuando el CLI es un paquete de Node, y si bloquea un comando lanzado por el
  agente. (c) Si bloquea a `meltemid.exe` y a `git.exe`. (d) Desde un proceso sin
  elevar: los valores del ajuste, la forma de una entrada en cada subclave, la
  clave de directivas y las carpetas protegidas por defecto. (e) Los rótulos de
  Seguridad de Windows en español e inglés, y si hay una forma documentada de abrir
  esa página. Nota en `docs/qa/`. Si (a) no se reproduce, el cambio vuelve a diseño
  (design P2, D1, D2)
- [ ] 1.2 La función de lectura en `meltemi-client`, con la característica
  `Win32_System_Registry` de `windows-sys`: «no aplica» fuera de Windows y «sin
  comprobar» ante lo que no se lee o no se conoce (D1, D2). Pruebas sobre una
  fuente de registro simulada en las tres plataformas, y una en Windows contra el
  registro real que solo comprueba que no falla ni escribe
- [ ] 1.3 La fila `folder-protection` de `doctor`, con sus estados, sus textos en
  los dos idiomas y `--json`; no es nunca una falla y no trae las listas (D3), con
  una prueba por estado. Ajustes y la paleta de la TUI la muestran; en el
  escritorio, «Copiar la ruta»

## 2. El proyecto, la escritura que falla y las superficies

- [ ] 2.1 Contrato: el dato de `project/list` y el evento
  `folder_protection_suspected`. Esquemas `proto/schemas/v1/project-list.schema.json`
  y `session-event.schema.json`, con casos de conformidad
- [ ] 2.2 El daemon lo dice en `project/list`, leyendo en cada consulta (D3), con
  pruebas sobre la fuente simulada: dentro, fuera, tras una unión, y el ejecutable
  permitido, sin permitir y tras un lanzador
- [ ] 2.3 El daemon anota el evento tras la escritura que falla (D3), con e2e sobre
  el agente simulado: una que falla dentro, una fuera, una con el ejecutable
  permitido y un comando
- [ ] 2.4 Escritorio: el aviso al abrir el proyecto y la línea bajo el fallo
  (design, Pantallas), con pruebas de módulo y los dos idiomas
- [ ] 2.5 Android: la línea bajo el fallo en la conversación de `Mobile.svelte`,
  sin acción; delta de `mobile-companion`
- [ ] 2.6 TUI: el aviso y la línea, con gemelo ASCII. CLI: la línea de
  `meltemi projects`, y `watch` y `log` dicen el evento en palabras; ayuda y
  referencia regenerada
- [ ] 2.7 Documentación en español e inglés: `docs/plataformas.md`, `docs/faq.md`
  y sus pares en `docs/es/`, con los dos remedios; `docs/plan-de-cambios.md`
- [ ] 2.8 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados. Una búsqueda en el código confirma que nada escribe esas
  claves ni invoca `Set-MpPreference` o `Add-MpPreference` (D5)
- [ ] 2.9 Con una sesión real en Windows, proyecto en Documentos: `doctor` avisa,
  abrir el proyecto avisa, la escritura falla con su causa probable. Tras permitir
  el ejecutable a mano en Seguridad de Windows, los tres callan y la escritura
  pasa. Nota en `docs/qa/`
