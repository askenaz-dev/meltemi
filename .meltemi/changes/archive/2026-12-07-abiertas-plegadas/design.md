# Design — abiertas-plegadas

## Decisions

### D1 — El título es el control

Un botón con `aria-expanded` y la cuenta a la vista. Sin transición: en la barra nada
se anima.

### D2 — La elección es una preferencia de disposición

Vive con el resto del estado de la superficie, en `desktop-ui.json`. El campo existe
en los dos lados, la interfaz y el host: el host escribe el objeto entero y un campo
que no conoce se pierde en cada guardado.

### D3 — Ausente significa plegada

El caso frecuente son pocas pestañas, y la tira ya las enseña todas.
