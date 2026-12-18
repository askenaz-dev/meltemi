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

- [ ] 3.1 `send-key.ts`: Enter envía o encola, Mayús+Enter salta de línea y la
  composición IME se respeta, en los dos compositores (design D6), con pruebas.
  Design system, ayuda y enmienda de `escritorio-compacto` E4
- [ ] 3.2 El ancho de la barra lateral se ajusta y se recuerda (design D7), con
  pruebas

## 4. Cierre

- [ ] 4.1 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados
- [ ] 4.2 Una sesión con permisos en la app compilada: nada parpadea ni se apila, y
  Enter envía. Nota en `docs/qa/`
