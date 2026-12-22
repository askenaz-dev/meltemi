# Tasks — modo-sin-preguntas

Un commit atómico por tarea, con referencia `(modo-sin-preguntas N.M)` y sin trailers
de co-autoría. El grupo 0 es del mantenedor y va antes que todo. El grupo 1 se fusiona
antes de que ninguna superficie ofrezca el modo.

## 0. La firma

- [x] 0.1 El mantenedor firma `enmienda.md` (design P1) y responde P2 a P7
- [x] 0.2 Aplicar la enmienda a `.meltemi/constitution.md` con su fecha en el
  encabezado, a `meltemi.md` y correr `meltemi project`; la prueba `dogfood` pasa

## 1. El motor

El requisito «Modos de autonomía como posturas por sesión» lo modifica también
`herramientas-internas-del-agente`. El cambio que se archive segundo rehace su delta
sobre el texto vigente antes de archivar. La revisión independiente obligó a
modificar tres requisitos más de `permission-rules`: «Motor de reglas y
precedencia», «Un prefijo de comando no permite lo que se encadena tras él» y «Lo
que gobierna al agente solo lo abre una regla que lo nombra». Vale la misma regla
para cualquier cambio que los toque.

- [x] 1.1 `AutonomyMode::Full` en el contrato (`full`), con `until` y `acknowledged`
  en `session/set-autonomy` y en el arranque; casos de conformidad; el comentario
  «no hay cuarto» se sustituye por la frontera nueva (design D1, D3)
- [x] 1.2 `Governance::decide` concede en `full` lo que llega al paso 5, con
  procedencia `mode:full`; pruebas de la tabla entera, incluidas el `deny`, los
  archivos sellados, la pregunta del agente y la regla que decide antes (D1, D2)
- [x] 1.3 El daemon rehúsa `full` sin `acknowledged`, en un flujo de postura fija y
  desde cualquier archivo; una sesión nacida de otra no lo hereda (D3), con e2e
- [x] 1.4 Alcance: el final del turno devuelve el modo anterior, también al
  interrumpir y al fallar; la cola corre ya sin él (D4), con e2e
- [x] 1.5 Continuar una conversación que lo tenía arranca en el modo anterior (D5),
  con e2e
- [x] 1.6 El tramo en el registro: entrada, salida con su causa y recuento por clase
  con los archivos que gobiernan nombrados (D8), con e2e
- [x] 1.7 El ofrecimiento de modo nunca propone `full` (D3), con prueba
- [x] 1.8 **Revisión independiente**: otra sesión ataca el motor sin ver este
  razonamiento. Busca cómo llegar a `full` sin el acto explícito, cómo conservarlo más
  allá de su alcance y cómo quitar un `deny` desde dentro. Cada hallazgo, con prueba

## 2. Escritorio y Android

- [x] 2.1 La entrada en la lista de autonomía y la advertencia, con el foco en
  cancelar y la guarda del primer medio segundo (D3, D7); pruebas de interfaz
- [x] 2.2 La señal en compositor, conversación, barra lateral y barra de estado, sin
  animación y con palabra (D7); catálogo de mensajes en español e inglés
- [x] 2.3 La línea de cierre con el recuento y el acceso al registro del tramo (D8)
- [x] 2.4 La línea al retomar (D5)
- [x] 2.5 El compañero Android: entrada, advertencia, segunda pulsación, señal en
  cabecera y lista, recuento (D9); su escenario corre en `npm run test:full-ui`,
  que monta el compañero sobre el mismo daemon simulado que el escritorio
- [ ] 2.6 Escenario de navegador que recorre activar, trabajar, terminar el turno y
  leer el recuento

## 3. TUI y CLI

- [ ] 3.1 La entrada en la lista de autonomía del shell con su confirmación, la
  cabecera con símbolo y gemelo ASCII, y el recuento (D7)
- [ ] 3.2 `meltemi autonomy <sesión> full --until … [--yes]` y la misma regla en los
  verbos de arranque; ayuda y códigos de salida (D3)

## 4. Documentación y prueba

- [ ] 4.1 `docs/sesion-libre.md`, `docs/agentes.md`, la referencia de la CLI y sus
  pares en inglés: qué concede, qué no, que un `deny` de comando es un cinturón y no
  una garantía, y qué mirar en el recuento
- [ ] 4.2 `docs/ux/design-system.md`: la señal del modo y su tono
- [ ] 4.3 Sesión real con Claude Code y, si está instalado, con Codex: la misma
  instrucción en «Autónomo» y sin preguntas, con las decisiones contadas; nota en
  `docs/qa/`
- [ ] 4.4 `docs/plan-de-cambios.md` y archivo del cambio
