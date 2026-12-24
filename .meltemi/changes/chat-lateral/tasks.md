# Tasks — chat-lateral

Un commit atómico por tarea, con referencia `(chat-lateral N.M)` y sin trailers de
co-autoría. Depende de `paneles-a-un-gesto` grupo 1. El grupo 3 depende de
`conversacion-que-continua` (el id del agente guardado al abrir).

## 1. Contrato y motor

- [ ] 1.1 **Medir antes de prometer**: con el CLI real de Claude, bifurcar una
  conversación viva y en pleno turno; qué historial ve la nueva y si la original queda
  intacta. Lo mismo con el CLI de Codex pineado. Nota en `docs/research/` con fecha y
  versiones
- [ ] 1.2 `sideOf` y `context` en el arranque de sesión, el contexto aplicado en la
  respuesta, y `sideOf` en metadatos y listado; casos de conformidad (design D1)
- [ ] 1.3 El resumen de contexto compuesto del registro, acotado y saneado (D2), con
  pruebas sobre registros de prueba. Es el compositor del informe de traspaso de
  `conversacion-que-continua` (su D9): si ya existe, se reutiliza y esta tarea solo
  añade su uso en la sesión lateral
- [ ] 1.4 La postura fija del lateral: lecturas pasan, lo demás pregunta, sin reglas
  `allow`, sin modo, con `deny` (D3); pruebas de la tabla entera y e2e
- [ ] 1.5 El lateral cuenta para el límite de sesiones y se pausa antes que una
  conversación (D5), con e2e
- [ ] 1.6 Convertir un lateral en conversación (D5), con e2e
- [ ] 1.7 **Revisión independiente** de la postura: otra sesión busca cómo hacer que
  un lateral escriba o ejecute sin preguntar

## 2. Escritorio

- [ ] 2.1 La pestaña «Chat lateral»: elección de agente y de contexto, conversación y
  compositor compacto (D4, D7)
- [ ] 2.2 La cabecera que dice el contexto, el resumen plegado y el aviso de por qué no
  se bifurcó (D2)
- [ ] 2.3 El permiso en el compositor del lateral y su nombre en la bandeja (D7)
- [ ] 2.4 La marca en la fila de la principal, «Laterales anteriores», «Llevar al
  compositor» y «Convertir en conversación» (D5, D6)
- [ ] 2.5 Catálogo de mensajes en español e inglés; escenario de navegador que pregunta
  con un turno en curso

## 3. Bifurcación

- [ ] 3.1 La capacidad en el adaptador de Claude, si 1.1 la da por segura: una petición
  distinta de reanudar, con la prueba que hoy prohíbe bifurcar al reanudar intacta (D2)
- [ ] 3.2 El proveedor simulado bifurca, y el e2e comprueba que la original no cambia
- [ ] 3.3 Codex, si 1.1 lo permite; si no, queda anotado con su versión

## 4. Las otras superficies

- [ ] 4.1 TUI: la tecla, la vista del lateral y el anidado en la lista (D8)
- [ ] 4.2 `meltemi ask` con sus banderas y sus códigos de salida (D8)
- [ ] 4.3 Android: listar, leer y seguir un lateral; sin crear (D8); escenario en
  `npm run test:mobile-ui`

## 5. Cierre

- [ ] 5.1 Quitar «Chat lateral sobre la misma sesión» del fuera de alcance de
  `bifurcar-y-traspasar` y anotar lo que comparten
- [ ] 5.2 `docs/sesion-libre.md`, `docs/agentes.md` (qué agente bifurca), la referencia
  de la CLI y sus pares en inglés
- [ ] 5.3 Prueba con una sesión real: preguntar con el turno en curso, con el mismo
  agente y con otro; nota en `docs/qa/`
- [ ] 5.4 `docs/plan-de-cambios.md` y archivo del cambio
