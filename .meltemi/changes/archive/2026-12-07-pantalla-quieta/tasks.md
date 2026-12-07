# Tareas — pantalla-quieta

Vía rápida: gate único al final. Un commit atómico por tarea, con referencia
`(pantalla-quieta N.M)` y sin trailers de co-autoría.

## 1. Medir

- [x] 1.1 Sonda de estabilidad por CDP (`desktop/ui/scripts/probe-session.mjs`)
  y medición del binario sin cambios: lecturas del registro, desplazamiento del
  transcript, saltos de disposición y desplazamiento del documento

## 2. El transcript

- [x] 2.1 `lib/log-tail.ts`: lectura desde lo que ya se tiene, hasta el final,
  agrupada, sin reemplazar ni repetir (design D1, D3, D4, D5), con pruebas
- [x] 2.2 `SessionDetail` lee por ahí: suscribirse antes de leer, repetir al
  reconectar, marca de corte en su sitio, y el ancla al final por alto del
  contenido (design D2, D6)
- [x] 2.3 Refrescar la lista conserva el objeto de cada sesión que no cambió

## 3. Las medidas

- [x] 3.1 Cabecera de una fila, compositor con su alto desde el principio y barra
  de estado por su propio ancho (design D7)
- [x] 3.2 El documento no se desplaza (design D8) y el arranque no enseña Ajustes
  <!-- 2026-12-04: la misma rama escondía un defecto que ya estaba anotado en el
  smoke de senales-de-vida: «Nueva sesión» de la barra lateral abría Ajustes.
  Quitar el destello sin más la habría dejado en blanco, así que esa entrada y la
  de la paleta abren ahora el compositor. -->

## 4. Cierre

- [x] 4.1 Gates del frontend y del workspace verdes; `meltemi validate` limpio y
  `meltemi verify` con todos los escenarios enlazados
- [x] 4.2 La misma medición sobre el binario con los cambios, y capturas a 900,
  1200 y 1600 px en los dos idiomas. Nota en `docs/qa/`
