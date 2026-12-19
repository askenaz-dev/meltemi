# Tasks — permisos-sin-ruido

Un commit atómico por tarea, con referencia `(permisos-sin-ruido N.M)` y sin
trailers de co-autoría. Cada grupo se puede fusionar y publicar por separado; el 1
va primero.

## 1. Los huecos

- [x] 1.1 Contención sobre la ruta resuelta: `..`, enlaces, uniones y archivos que
  aún no existen (design D2), con pruebas en las tres plataformas
- [x] 1.2 Rutas que gobiernan, relativas al árbol, y los dos archivos que ninguna
  regla concede (D2), con pruebas, incluido un árbol bajo `.claude/worktrees/`
- [x] 1.3 Los modos conceden por lista; lo desconocido y lo de fuera pregunta (D2, D3).
  Corrige la prueba que hoy da por bueno lo contrario
- [x] 1.4 Límite de palabra en los prefijos `allow` (D2), con pruebas
- [x] 1.5 Punto de restauración disponible para quien decide borrar y mover (D2)
- [x] 1.6 Continuar una sesión terminada conserva su autonomía (D7), con e2e

## 2. Una pregunta por llamada

- [x] 2.1 El canal privado dice quién pregunta, y el adaptador contesta la segunda
  consulta con la decisión tomada (D1), con pruebas de cada diferencia
- [x] 2.2 El proveedor simulado consulta dos veces por una ruta protegida, como el
  real, y el e2e cuenta una petición
- [x] 2.3 El gancho entrega la respuesta de `AskUserQuestion` (D1), con prueba
- [x] 2.4 `PowerShell` es ejecución; `Glob` y `Grep` sin ruta nombran su directorio
  (D4); la escritura viaja como `diff` (D8), con pruebas

## 3. Reglas vivas

- [ ] 3.1 Ámbito de sesión en el contrato y en la evaluación; la regla del usuario
  concede en semi y autónomo (D3), con pruebas de la tabla entera
- [ ] 3.2 La propuesta de regla se calcula en el daemon y viaja en la cola, con
  comando, ruta y extracto (D5, D8); casos de conformidad
- [ ] 3.3 La regla decidida rige en las sesiones vivas y resuelve lo que espera (D5),
  con e2e
- [ ] 3.4 `permission/rules`, `permission/forget`, los eventos y el resultado honesto
  de guardar (D6), con e2e

## 4. Autonomía y lecturas

- [ ] 4.1 `session/set-autonomy` y `autonomy_changed` (D7), con e2e
- [ ] 4.2 El ofrecimiento tras tres concesiones (D7), con pruebas
- [ ] 4.3 La lectura contenida y sus excepciones; `project-reads` en la configuración
  (D4), con pruebas

## 5. Superficies

- [ ] 5.1 Escritorio: la pregunta en el compositor, con el extracto, los números y
  «Siempre…»; la fila que espera (D5, D8, D9), con pruebas de módulo
- [ ] 5.2 Escritorio: la autonomía y las reglas en el compositor, y el ofrecimiento
  (D7)
- [ ] 5.3 Escritorio: la bandeja con lo mismo
- [ ] 5.4 Android: extracto, reglas y autonomía, con los dos pasos (D5, D7)
- [ ] 5.5 TUI: bandeja, razón y autonomía; se retira la regla por herramienta
- [ ] 5.6 CLI: `autonomy`, `rules`, `forget` y `--remember`; el aprobador usa la
  propuesta del daemon; ayuda y referencia
- [ ] 5.7 Pruebas de navegador de escritorio y Android sobre un daemon simulado

## 6. Cierre

- [ ] 6.1 `docs/sesion-libre.md`, `docs/agentes.md` y la referencia, en sus dos
  idiomas; design system; `docs/plan-de-cambios.md`; se retira
  `regla-precisa-en-la-bandeja` y se recorta `auditar-reglas-y-procedencia`
- [ ] 6.2 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados
- [ ] 6.3 Con el CLI real de Claude: crear tres agentes en `.claude/agents/` pide una
  decisión y ninguna repetida; una pregunta del agente se contesta una vez. Nota en
  `docs/qa/`
