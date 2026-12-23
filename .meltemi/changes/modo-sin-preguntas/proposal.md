# modo-sin-preguntas

> Vía completa, con enmienda constitucional: añade un cuarto modo de autonomía,
> cambia el contrato y las cuatro superficies, y enmienda la constitución §3 y el
> «Bypass no existirá» de `modos-de-autonomia`. Nace del análisis
> `docs/research/replanteo-sesiones-y-flota-2026-12-18.md` (secciones 1.7 y 5.4) y es
> el cambio que `permisos-sin-ruido` dejó nombrado. **La firma del mantenedor es
> condición para escribir código**, no solo para archivar.

## Why

El mantenedor lo pidió de viva voz en su video del 18 de diciembre: un modo de
permiso total, con advertencia, como el de Claude Code. «Preguntando cien veces
antes de ejecutar algo» dan ganas de abandonar el proyecto.

`permisos-sin-ruido` quitó las preguntas repetidas y dio reglas de sesión, pero
dejó escrito su límite: «Autónomo» sigue preguntando por cada comando nuevo, por la
red y por lo que sale del proyecto, porque la constitución §3 exige aprobación
explícita para lo irreversible «incluso en modo autónomo». En la sesión real del 19
de diciembre (`docs/qa/2026-12-19-permisos-sin-ruido-smoke.md`), tres instrucciones
todavía pidieron cuatro decisiones: una escritura en `.claude/agents/`, un comando,
una herramienta interna y una pregunta del agente. Quien deja una tarea larga y se
aleja vuelve a una sesión parada en la primera de ellas. Con este modo solo
quedaría la pregunta.

Los agentes vecinos ofrecen este modo saltándose el control. Meltemi puede ofrecerlo
sin saltarse nada: cada llamada sigue pasando por el proxy y queda escrita con quién
la concedió. Lo que cambia es que, durante un tramo que la persona elige, quien
concede es el modo y no ella. Lo que se pierde es la pregunta; lo que se conserva es
el registro, el punto de restauración y lo que la persona denegó por escrito.

Hoy el contrato dice «hay tres modos y no hay cuarto», y la spec viva lo repite en
lenguaje normativo para que nadie lo añada en silencio. Este cambio lo deroga por
escrito, con la firma de quien puede hacerlo.

## What Changes

- **Un cuarto modo, «Sin preguntas»** (`full` en el contrato). Concede todo lo que
  hoy pregunta: comandos, red, lo que está fuera del proyecto y los archivos que
  gobiernan al agente.
- **Tres cosas siguen sin pasar.** Lo que la persona denegó por escrito se deniega.
  Los archivos de reglas y de configuración de Meltemi siguen preguntando: un agente
  que pudiera escribirlos borraría la denegación. Y una pregunta del agente a la
  persona sigue esperando su respuesta, porque no es un permiso.
- **Se activa a mano, con advertencia, para un turno o para la sesión.** Nunca es un
  valor por defecto, no se lee de ningún archivo, no se hereda a otra sesión y no
  vuelve solo al retomar una conversación.
- **Nada se salta.** Cada llamada pasa por el proxy y queda en el registro con el
  modo que la concedió. El punto de restauración se toma igual.
- **Se ve siempre.** El compositor, la barra lateral y la barra de estado dicen que
  la sesión corre sin preguntas, con símbolo y palabra. Se sale con un gesto.
- **Rinde cuentas al terminar.** Al acabar el turno o al salir del modo, la
  conversación dice cuántas llamadas concedió y de qué clase, con acceso al registro.
- **La constitución §3 gana una frase**, y el requisito de los modos deja de decir
  que lo irreversible escala en todos.

## Capabilities

### Modified Capabilities

- `permission-rules`: el modo `full`, lo que concede, lo que no, su activación y su
  final.
- `acp-session`: el registro del tramo sin preguntas y su recuento.
- `gui-shell`, `tui-shell`, `cli-contract`, `mobile-companion`: la advertencia, la
  señal permanente y la salida en cada superficie.

## Impact

- `.meltemi/constitution.md` (§3), `meltemi.md`, `docs/sesion-libre.md` y su par en
  inglés.
- `proto/` (`AutonomyMode`, `session/set-autonomy`, eventos del registro),
  `core/meltemid/src/{governance,permissions,server,session,acp}.rs`, `tui/`,
  `desktop/ui/` (escritorio y Android).
- Sin dependencias nuevas y sin red.
- Cuatro entregas. La primera es el motor, con su revisión independiente antes de
  que ninguna superficie lo ofrezca.

## Fuera de alcance

- **Lanzar el CLI del agente con sus propios permisos apagados.** Meltemi contesta
  cada petición; no le dice al agente que deje de pedir. Si lo hiciera, dejaría de
  ver las llamadas y el registro quedaría hueco.
- **Una lista de comandos peligrosos que pregunte incluso sin preguntas.** Exige
  interpretar el shell, y un intérprete que se equivoca promete una protección que
  no da. La protección que existe es la regla `deny`, que la persona escribe.
- **Un valor por defecto por proyecto, por configuración o por receta.** Es la
  frontera que la enmienda conserva.
- **Trabajo sin vigilancia fuera de un repositorio** como modo de producto:
  `primera-travesia`, decisión D-pendiente del mantenedor.
- Aislar la sesión en un contenedor o en una máquina virtual. Queda anotado como
  propuesta futura, `sesion-en-caja`: es la defensa de fondo que este modo no trae.
