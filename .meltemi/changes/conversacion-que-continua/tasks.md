# Tasks — conversacion-que-continua

Un commit atómico por tarea, con referencia `(conversacion-que-continua N.M)` y sin
trailers de co-autoría. Cada grupo se puede fusionar y publicar por separado; el 1 va
primero, el 3.2 espera a P4, el 4.3 a P5 y el 5 a P3.

## 1. Medir y dejar de perder

- [x] 1.1 Medir antes de prometer, con el CLI real de Claude Code: cargar una
  conversación tras matar el proceso a mitad de turno, tras un turno fallido, tras
  reiniciar el daemon y tras mover la carpeta; qué modelo y esfuerzo rigen después y
  cuánto tarda. Qué anuncian sobre carga los demás agentes. Tabla con fecha en
  `docs/agentes.md`. Si la carga tras un corte falla, esos casos pasan a `handoff` y
  el design se corrige antes de seguir (design D1, D5). Medido el
  2026-12-24 con Claude Code 2.1.336: la tabla está en
  `docs/qa/2026-12-24-conversacion-medida.md` y no en `docs/agentes.md`. La carga
  tras un corte funciona, pero el CLI vuelve con su modelo predeterminado: D8 manda
  el modelo y el esfuerzo. Codex no se midió (CLI 0.77.0, el adaptador pide 0.156.1)
- [x] 1.2 `agent_session_opened` en el contrato y en el log, la nota en el índice al
  abrir, y el índice reconstruido que lo conserva (D1); casos de conformidad y e2e de
  turno fallido, caída del daemon e índice borrado
- [x] 1.3 La instrucción que abre un tramo se registra al abrirlo; `prompt_sent` nombra
  su instrucción; `instruction_unsent` al cerrar con cola (D6); conformidad y e2e de
  arranque fallido y de detener con dos encoladas
- [x] 1.4 `error` con `phase` y `cause` (D7), con pruebas sobre el proveedor simulado
  para cada fase y con un agente sin causa estructurada
- [x] 1.5 Escritorio y Android: la burbuja «no enviada» con «Reenviar» y «Editar»; la
  frase del fallo por clase y fase, con «Ver lo que dijo el agente»; la expresión
  regular solo para registros anteriores (D6, D7), con pruebas de módulo del plegado
- [x] 1.6 El día en la cabecera, en la pestaña sin título y en la TUI (Pantallas), con
  pruebas del formato en los dos idiomas

## 2. La conversación en el contrato

- [x] 2.1 `conversationId` y `continuity` en `session_started`, en el índice y en
  `session/list`; la raíz de las cadenas `resumedFrom` ya escritas (D2); conformidad y
  pruebas del plegado, incluida una cadena ramificada
- [x] 2.2 Motivos propios `idle_cap`, `user` y `daemon_stopped` en `session_ended`
  (D3). Primero, un e2e que fije lo que hoy se registra en los tres casos
- [x] 2.3 `conversation/list` con estado, pausa, `continuation` y lo que no salió (D2,
  D3, D5); el registro dice si la abrió una persona o un flujo; conformidad y e2e por
  cada motivo y cada continuación
- [x] 2.4 `conversation/log` y `conversation/watch` (D2), con e2e de paginación entre
  tramos y de seguir un tramo que nace después
- [x] 2.5 `session/direct` sobre la conversación: cualquier id de tramo, un solo tramo
  vivo, respuesta al existir el tramo, `retried`, y el intento fallido que no degrada
  (D4, D5); e2e de dos clientes a la vez

## 3. La postura al continuar

- [x] 3.1 Servidores MCP declarados, punto de restauración y último modelo y esfuerzo
  confirmados en el tramo nuevo (D8), con un e2e por cada uno
- [x] 3.2 Reglas de sesión guardadas por conversación en la memoria del daemon; el
  registro no las devuelve (D8, P4); e2e de pausa y de reinicio
- [x] 3.3 `mode` en `session/direct`, con `autonomy_changed` y el rehúso sobre una
  sesión viva (D8), con e2e
- [x] 3.4 Revisión independiente: otra sesión ataca lo que se concede tras una pausa
  —reglas que sobreviven, autonomía al continuar, un registro manipulado, dos
  clientes— sin ver este razonamiento. Sus hallazgos, con prueba, antes de publicar

## 4. Superficies

- [x] 4.1 Escritorio: una pestaña y una entrada por conversación, el hilo con sus
  separadores, «en pausa» y «falló», «Pausar» (D3, D10). El estado guardado de
  pestañas y de grupos pasa a conversaciones sin perder lo abierto; pruebas de módulo
- [x] 4.2 Escritorio: el compositor que nunca se retira, con las frases de retomar y
  reintentar, la autonomía en la pausa y el aviso de un fallo fuera de la vista; se
  retira `conv.closed` (D5)
- [x] 4.3 Android (`Mobile.svelte`): lista e hilo por conversación, el campo en la
  pausa con su frase y `detach`, «Reenviar», controles de 48 px (D10, P5); prueba en
  `desktop/tests/scenarios_mobile.rs`
- [x] 4.4 TUI: fila por conversación con `‖`, `=` y «en pausa»; hilo con líneas de
  pausa; el pie dice qué hará `Enter`; teclas de detalle del fallo y de reenviar (D10)
- [x] 4.5 CLI: `conversations`, `continue` con `--last` y `--mode`, `log --thread` y
  `watch --thread`; ayuda y referencia regeneradas
- [x] 4.6 Pruebas de navegador de escritorio y Android sobre un daemon simulado:
  pausa, retomar, arranque fallido y reenvío

## 5. El informe de traspaso

- [x] 5.1 El compositor del informe en el daemon, acotado y saneado;
  `conversation/handoff-report`; `handoff` en `session/direct` y `handed_off` (D9);
  conformidad y e2e con un agente simulado que no anuncia carga
- [x] 5.2 Escritorio: la frase del caso, la pestaña «Informe» editable —un diálogo
  hasta que exista el panel de `paneles-a-un-gesto`—, la carga rehusada con sus dos
  salidas y la configuración ausente (D5, D9)
- [x] 5.3 Android, TUI y CLI: el informe de solo lectura; `--report`, `--report-file`
  y `--no-report`, con pruebas

## 6. Cierre

- [x] 6.1 `docs/sesion-libre.md`, `docs/agentes.md`, `docs/paridad-nucleo.md` y la
  referencia, en sus dos idiomas; la fila «en pausa» en `docs/ux/design-system.md`;
  `docs/plan-de-cambios.md`; se anota en `sesion-con-agentes` y en
  `bifurcar-y-traspasar` lo que este cambio les toma
- [ ] 6.2 Gates verdes, `meltemi validate` limpio y `meltemi verify` con los escenarios
  enlazados
- [ ] 6.3 Con una sesión real de Claude Code: dejar vencer la espera y retomar
  escribiendo; matar el proceso a mitad de turno y retomar; reiniciar el daemon y
  retomar; forzar un arranque fallido y reenviar. Con Codex, continuar con el informe.
  Desde el teléfono, retomar. Nota en `docs/qa/`
