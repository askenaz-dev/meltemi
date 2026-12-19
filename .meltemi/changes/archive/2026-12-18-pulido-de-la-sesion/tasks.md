# Tareas — pulido-de-la-sesion

Vía rápida: gate único al final. Un commit atómico por tarea, con referencia
`(pulido-de-la-sesion N.M)` y sin trailers de co-autoría.

## 1. Lo que parpadea y lo que se apila

- [x] 1.1 `link.ts` y el almacén de conexión: un enlace igual no se publica otra vez;
  los datos sin notificación se refrescan en su lugar (design D1, D2), con pruebas
- [x] 1.2 Pedir y decidir un permiso no deja avisos; un aviso repetido se renueva; el
  vencimiento nombra la sesión (design D3), con pruebas

## 2. Lo que se lee

- [x] 2.1 Un fragmento vacío se cuenta y no se pinta (design D4), con pruebas
- [x] 2.2 `permission-words.ts`: rótulos genéricos y clases de operación en el idioma
  de la superficie, en la conversación, la bandeja y el compañero (design D5), con
  pruebas

## 3. Lo que se toca

- [x] 3.1 `send-key.ts`: Enter envía o encola, Mayús+Enter salta de línea y la
  composición IME se respeta, en los dos compositores (design D6), con pruebas.
  Design system, ayuda y enmienda de `escritorio-compacto` E4
- [x] 3.2 El ancho de la barra lateral se ajusta y se recuerda (design D7), con
  pruebas

- [x] 3.3 Prueba de navegador sobre la app real con un daemon simulado
  (`npm run test:polish-ui`): el parpadeo, la pila de avisos, las teclas, el ancho y
  el aviso de versión
  <!-- 2026-12-18: sin D1 falla con «The waiting permission blinked»; sin D4, con
  «A fragment with nothing in it drew a line». -->

## 4. El teléfono

<!-- 2026-12-18: el propietario preguntó por la app móvil antes de fusionar. La
revisión encontró el mismo defecto y cuatro propios, más el aviso que faltaba en el
daemon. -->

- [x] 4.1 El daemon notifica la salida de una petición vencida (design D8), con prueba
- [x] 4.2 El compañero no parpadea, cuenta lo que espera, dice finales y errores con
  palabras y marca solo lo que persiste (design D9), con pruebas de módulo y de
  navegador

## 5. Cierre

- [x] 5.1 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados
- [x] 5.2 Una sesión con permisos en la app compilada: nada parpadea ni se apila, y
  Enter envía. Nota en `docs/qa/`
