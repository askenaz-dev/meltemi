# Tasks — reglas-de-un-repositorio-ajeno

Un commit atómico por tarea, con referencia `(reglas-de-un-repositorio-ajeno N.M)` y
sin trailers de co-autoría. Cada grupo se puede fusionar y publicar por separado; el
1 va primero y ya cierra el hueco.
El grupo 2 completa la paridad de §4 para los dos verbos que añade el 1: hasta
entonces su fila en `docs/paridad-nucleo.md` lo declara pendiente.

## 1. El motor y la terminal

- [x] 1.1 Medir antes de prometer: un repositorio de prueba cuyo
  `.meltemi/permissions.toml` trae `allow` para `execute` sin prefijo, y otro que
  pisa un `deny` global. Una prueba en `core/meltemid/tests/governance.rs` fija lo
  que hoy concede cada uno; es la que este grupo vuelve del revés
- [x] 1.2 La carga separa las reglas del proyecto: `deny` rige, `allow` aceptado
  rige, `allow` sin aceptar se guarda aparte (design D1), con pruebas de los cinco
  flujos que abren sesión
- [x] 1.3 La aceptación en `<config>/accepted-rules/`: una regla es sus cinco
  campos; leer, aceptar, dejar, retirar y limpiar las que ya no están (D2, D3), con
  pruebas de reordenar, cambiar un campo, mover el proyecto y un worktree de tarea
- [x] 1.4 Esa carpeta no la concede ninguna regla ni modo, por ninguno de sus
  nombres (D3), con pruebas en las tres plataformas junto a las de `tree.rs`
- [x] 1.5 Crear una regla de proyecto al decidir la deja aceptada; una igual a una
  que espera la acepta sin duplicarla; el fallo al guardar se dice (D4), con e2e en
  `e2e_reglas_vivas`
- [x] 1.6 Contrato: `permission/project-rules` y `permission/accept-rules` con su
  huella; los dos eventos; `project/list` y `permission/rules` con las que esperan
  (D5, D6). Esquemas en `proto/schemas/v1/` y casos de conformidad, incluida la
  huella que no coincide
- [x] 1.7 Aceptar rige en las sesiones vivas del proyecto y resuelve lo que
  esperaba; retirar rige desde la siguiente petición (D5), con e2e
- [x] 1.8 CLI: `projects rules`, `projects accept <raíz> <huella> [<n>…]`,
  `projects withdraw`, la línea de `rules <sesión>`; ayuda y referencia
  regenerada; fila en `docs/paridad-nucleo.md`

## 2. Las superficies

- [x] 2.1 La entrada de la cola lleva la regla sin aceptar que la habría
  concedido (D6), con pruebas y caso de conformidad
- [x] 2.2 Escritorio: la sección del proyecto en Permisos, con las tres salidas,
  la confirmación de la regla amplia y el archivo que cambió (design, Pantallas),
  con pruebas de módulo y los dos idiomas
- [x] 2.3 Escritorio: la línea del menú de autonomía, la frase en la petición y
  el aviso de reglas nuevas
- [x] 2.4 Android: la frase en la petición de `Mobile.svelte`, sin acción de
  aceptar (D7); delta de `mobile-companion`
- [x] 2.5 TUI: `reglas del proyecto` en la paleta, sus teclas y la frase en la
  bandeja, con gemelo ASCII
- [x] 2.6 Pruebas de navegador de escritorio y Android sobre un daemon simulado:
  aceptar todas, una a una, dejar, y la huella que cambió

## 3. Cierre

- [x] 3.1 Revisión independiente: otra sesión, sin ver este diseño, intenta que
  una regla del repositorio rija sin aceptación. Como mínimo: una regla igual salvo
  mayúsculas o espacios, el archivo detrás de un enlace, un cambio entre mirar y
  aceptar, la aceptación escrita por una edición, por un traslado de carpeta y por
  un comando, un worktree de tarea, y el proyecto abierto por otra ruta. Cada
  hallazgo, con su prueba. Nota en `docs/qa/2026-12-25-reglas-de-un-repositorio-ajeno-revision.md`: ninguna forma encontrada; 18 pruebas en la suite
- [x] 3.2 Documentación en español e inglés: `docs/sesion-libre.md` y su par en
  `docs/es/`, qué ve quien actualiza, el design system y `docs/plan-de-cambios.md`
- [ ] 3.3 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados
- [ ] 3.4 Con una sesión real: clonar un repositorio con tres reglas, ver que
  ninguna rige, aceptar dos desde el escritorio y la tercera desde la CLI, hacer un
  `git pull` que cambia una y ver que vuelve a esperar. Nota en `docs/qa/`
