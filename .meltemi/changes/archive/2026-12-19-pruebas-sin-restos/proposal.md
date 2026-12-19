# pruebas-sin-restos

> Vía rápida: los artefactos de una vez y sin deltas, porque no cambia ningún
> requisito ni el comportamiento del producto, solo dónde guardan sus datos las
> pruebas. Gate del mantenedor dado el 2026-12-19, al elegir esta tarea. Nace de
> la entrega de `permisos-sin-ruido`.

## Why

`a_late_client_watches_a_session_it_did_not_start`, en
`core/meltemid/tests/e2e_permisos.rs`, falla a ratos en un equipo que repite la
suite: «the watcher received the stream of a session it never started». Falló 1 de
120 corridas sobre el código publicado y 3 de 35 unas horas después, en el mismo
equipo.

El daemon está bien. `DaemonState::for_test` guarda el estado de cada prueba en
`<temp>/meltemid-state-<pid>-<etiqueta>`, y nadie vacía ni borra esa carpeta.
Windows reutiliza los números de proceso, así que una corrida nueva abre los datos
de una vieja. La prueba pregunta por las sesiones del proyecto, toma la primera y
sigue una que terminó horas antes. Una sonda lo mostró: dos sesiones en la lista,
con horas de registro anteriores a la corrida.

La probabilidad crece con los restos. En el equipo del mantenedor había 5.332
carpetas. En un ejecutor de CI recién creado no ocurre, y por eso no se había
visto.

## What Changes

- El estado de prueba vive en una carpeta que ninguna corrida anterior pudo usar:
  una por proceso, con su número y el instante en que se creó. Dos daemons de la
  misma prueba con la misma etiqueta siguen compartiendo estado, que es como se
  prueba un reinicio.
- Esas carpetas están juntas en `<temp>/meltemid-state/`, y cada proceso borra al
  empezar las que llevan más de un día sin tocarse.
- La prueba que escribe la configuración antes de abrir el daemon pregunta dónde
  va, en vez de repetir la forma del nombre.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- Ninguna: no se toca ningún requisito ni escenario.

## Impact

- `core/meltemid/src/{lib.rs,server.rs,test_state.rs}` y
  `tui/tests/identity_exec.rs`.
- Cero dependencias, cero RPC. Ningún binario del producto usa el módulo.

## Fuera de alcance

- Borrar las carpetas antiguas, `<temp>/meltemid-state-*`: son del equipo de cada
  persona, que decide. El arreglo no las lee ni las toca.
- Las demás pruebas que usan el número de proceso. Se revisaron todas: vacían su
  carpeta al empezar, la borran al terminar o escriben siempre lo mismo.
