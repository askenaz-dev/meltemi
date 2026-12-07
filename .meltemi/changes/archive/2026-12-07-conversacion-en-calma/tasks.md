# Tareas — conversacion-en-calma

Vía rápida: gate único al final. Un commit atómico por tarea, con referencia
`(conversacion-en-calma N.M)` y sin trailers de co-autoría.

## 1. Los datos y las palabras

- [x] 1.1 `event-words.ts`: qué dato se dice de cada evento y cómo se lee el título
  de una herramienta (design D4), con pruebas

## 2. La conversación

- [x] 2.1 Un título largo se recorta en la pestaña y en la barra lateral
  <!-- 2026-12-05: defecto anterior a la tanda, visto al abrir la sesión de muestra:
  ninguna de las dos filas podía encoger y el texto se pintaba sobre la vista. -->
- [x] 2.2 Herramientas por id en toda la conversación, permisos adjuntos, hechos de la
  sesión reunidos y cierres que alcanzan al turno partido (design D1, D2, D3, D6);
  la vista los dibuja, dice los eventos en palabras y la cabecera nombra el trabajo

## 3. Cierre

- [x] 3.1 Gates verdes, `meltemi validate` limpio y `meltemi verify` con todos los
  escenarios enlazados
- [x] 3.2 La sesión de muestra antes y después en la app, con un permiso pendiente
  decidido desde la conversación. Nota en `docs/qa/`
