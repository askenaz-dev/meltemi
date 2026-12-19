# Design — pruebas-sin-restos

## Context

43 pruebas abren un daemon con `DaemonState::for_test(etiqueta)`, en cuatro
crates. La carpeta sale del número de proceso y la etiqueta, y sobrevive a la
prueba.

## Decisions

### D1 — Una carpeta que nadie usó, en vez de una que se vacía

El nombre gana el instante en que el proceso la creó, y se crea con una llamada
que falla si ya existe. Vaciar la del número repetido también serviría, pero
depende de poder borrarla: en Windows basta un archivo abierto por un antivirus
para que queden restos, que es el fallo que se quiere quitar.

Se elige una vez por proceso, no una por llamada. Varias pruebas levantan dos
daemons seguidos con la misma etiqueta para comprobar qué queda tras un reinicio,
y tienen que encontrar lo del primero.

### D2 — Los restos caducan, y solo los de la carpeta nueva

Cada proceso borra al empezar las carpetas hermanas que llevan un día sin tocarse,
igual que los adaptadores barren sus canales (`sweep_stale`). Borrar al soltar el
estado no es seguro: lo comparten las conexiones abiertas, y un reinicio lo
necesita después. El barrido nunca impide una prueba.

Solo mira dentro de `<temp>/meltemid-state/`. Las carpetas antiguas están fuera, a
propósito: no se borran miles de carpetas del equipo de alguien porque corrió una
prueba.

### D3 — La forma del nombre, en un sitio

`tui/tests/identity_exec.rs` repetía la forma de la carpeta para dejar allí una
configuración. Ahora la pide, porque ya no se puede deducir.
