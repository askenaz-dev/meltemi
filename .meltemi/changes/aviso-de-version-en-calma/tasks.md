# Tareas — aviso-de-version-en-calma

Vía rápida: gate único al final. Un commit atómico por tarea, con referencia
`(aviso-de-version-en-calma N.M)` y sin trailers de co-autoría.

## 1. El aviso

- [x] 1.1 `update-rows.ts` y el reloj: la consulta se repite con la aplicación abierta
  y solo abre la tarjeta (design D1, D2, D3), con pruebas
- [x] 1.2 Sale el botón de la franja; «Más tarde» deja la píldora en la barra de estado
  (design D4). Textos, `docs/actualizaciones.md` y enmienda de `escritorio-compacto` E6

## 2. Cierre

- [ ] 2.1 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados
- [ ] 2.2 La tarjeta y la píldora en la app compilada, con una versión nueva simulada.
  Nota en `docs/qa/`
