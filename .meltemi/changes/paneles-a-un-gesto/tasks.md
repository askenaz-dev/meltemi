# Tasks — paneles-a-un-gesto

Un commit atómico por tarea, con referencia `(paneles-a-un-gesto N.M)` y sin trailers
de co-autoría. Cada grupo se puede fusionar y publicar por separado.

## 1. El panel y su menú

- [x] 1.1 El panel lateral en `SessionDetail.svelte`: dos columnas a demanda, mínimos,
  borde ajustable con puntero y teclado, y el modo «encima» (design D1); pruebas de
  medidas a 900, 1280 y 1600 px
- [x] 1.2 Estado: ancho global y pestañas por conversación en `ui-state.ts` y
  `desktop/src/uistate.rs`, acotado a 50 conversaciones y con lectura de un archivo
  anterior (D1)
- [x] 1.3 El menú «+», sus acordes, las entradas del menú «Ver» y de la paleta, y la
  guarda de los atajos de una tecla dentro del panel (D2); pruebas de teclado
- [x] 1.4 Pestaña Registro; el conmutador sale de la cabecera (D5)
- [x] 1.5 Pestaña Archivos: árbol, búsqueda y lector de solo lectura con lo que ya usa
  el Editor (D4)
- [x] 1.6 Catálogo de mensajes en español e inglés; retirar `panel-dividido` de
  `.meltemi/changes/` con su nota en `docs/plan-de-cambios.md` (P1)

## 2. Los cambios de una sesión

- [x] 2.1 **Medir antes de prometer**: qué contiene el punto de restauración de una
  sesión libre (archivos sin seguimiento incluidos) y cuánto cuesta comparar en un
  repositorio grande; nota con las cifras
- [x] 2.2 `session/changes` y `session/diff` en `proto/`, con casos de conformidad, y
  en el daemon, sin tocar índice ni ramas (D3); pruebas con repositorio de prueba,
  carpeta sin repositorio y sesión en un carril
- [x] 2.3 La salida sin punto de restauración: archivos según el registro (D3)
- [x] 2.4 `meltemi changes <sesión>` con `--diff` y `--json` (D3), con pruebas
- [x] 2.5 La vista de cambios en la TUI (D3)

## 3. Cambios en las superficies

- [x] 3.1 Pestaña Cambios en el escritorio: lista, diff, actualización al terminar una
  herramienta, acciones por archivo y los tres estados vacíos (D3)
- [x] 3.2 El selector de tramo cuando la conversación tiene varios (D3)
- [x] 3.3 El compañero Android: el «+» de la cabecera y las hojas Cambios y Registro
  (D8); escenario en `npm run test:mobile-ui`

## 4. Tareas y la cabecera

- [ ] 4.1 Pestaña Tareas con trabajadores, participantes y cola; `LeadPanel.svelte`
  deja de ser una franja (D6)
  - Hecho: la pestaña con los tres, la cuenta de la cabecera y la franja retirada.
  - Falta: «Quitar» un mensaje de la cola. El daemon no tiene esa capacidad y este
    cambio no la decide (design, «Lo que la implementación precisó»).
- [x] 4.2 La cabecera en una fila: lo que sobra pasa al menú de la conversación y a la
  pestaña Sesión (D7); prueba al ancho mínimo
- [x] 4.3 La hoja Tareas del compañero (D8)

## 5. Cierre

- [ ] 5.1 Escenario de navegador: abrir cada pestaña con su acorde, estrechar la
  ventana hasta el modo «encima» y volver
- [ ] 5.2 Recorrido con teclado y con lector de pantalla
- [ ] 5.3 `docs/ux/design-system.md` («Shell architecture»), la guía del escritorio, la
  referencia de la CLI y sus pares en inglés
- [ ] 5.4 Prueba con una sesión real y nota en `docs/qa/`
- [ ] 5.5 `docs/plan-de-cambios.md` y archivo del cambio
