# Texto para ratificación

## Constitución §3

El párrafo queda igual salvo su última frase, que gana una continuación. En
negrita, lo que se añade.

> El daemon escucha en un socket local con permisos exclusivos del usuario. Los
> clientes remotos acceden al puente por SSH autenticado y cifrado. La ruta directa
> en la red local funciona sin cuenta Meltemi. El usuario puede habilitar un conector
> en su equipo para transportar un canal SSH mediante un relé de Meltemi. El conector
> inicia conexiones salientes y el equipo autoriza cada dispositivo expresamente. Sin
> cliente efectivo conectado se deniegan las peticiones según la gracia vigente. Los
> agentes operan en worktrees aislados. Las acciones con efectos externos
> irreversibles requieren aprobación explícita incluso en modo autónomo. **La persona
> puede renunciar a esa aprobación para una sesión concreta, con un acto explícito e
> informado que queda en el registro. La renuncia no es un valor por defecto, no se
> lee de ningún archivo, no se hereda y no levanta lo que la persona denegó por
> escrito ni protege menos los archivos que dicen qué se concede.**

## Lo que la enmienda no cambia

- Ningún modo omite el proxy de permisos. «Sin preguntas» concede a través de él, y
  cada llamada queda escrita con el modo que la concedió.
- La denegación sin clientes sigue igual para todo lo que todavía se pregunta.
- El registro apend-only y el punto de restauración.

## Lo que deroga

- `modos-de-autonomia`, design D6 («Bypass no existe, y se escribe para que no lo
  "arreglen"») y la frase de su propuesta «Bypass no existirá». Se conserva su
  intención: no hay modo que salte el proxy.
- En la spec viva `permission-rules`, requisito «Modos de autonomía como posturas por
  sesión», el punto 4: lo irreversible deja de escalar «en todos los modos» y pasa a
  escalar en todos salvo en el que la persona activó para renunciar a ello.
- El comentario del contrato sobre `AutonomyMode`: «There are three, and there is no
  fourth».

## Estado

**Firmada el 21 de diciembre de 2026 por Guillmar Ortiz**, en la sesión en que
aprobó este diseño con sus siete recomendaciones. La decisión está asentada en el
encabezado de la constitución con esa fecha, y el bloque proyectado la recoge
(`meltemi project`).
