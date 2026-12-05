# pantalla-quieta

> Vía rápida (fast-forward): deltas solo ADDED sobre `gui-shell`, cero daemon,
> cero contrato, cero dependencias. Primera de la tanda de la pantalla de
> sesión que el propietario aprobó el 2026-12-04; el orden completo está en
> `docs/plan-de-cambios.md`.

## Why

El propietario abrió una sesión en el escritorio y reportó que «al renderizar
la pantalla hace ruido, se están moviendo los componentes»: ocurre solo, cada
pocos segundos, sin tocar nada. El código explica por qué:

1. **El transcript se recarga cada 5 segundos.** La lista de sesiones sondea el
   daemon con un intervalo de 5 s y sigue montada detrás de la pestaña
   (`Sessions.svelte:42-49`, `App.svelte:570`). Cada sondeo reemplaza los
   objetos de sesión (`stores.ts:262-267`), el efecto que siembra el registro
   depende de ese objeto (`SessionDetail.svelte:359`) y vuelve a pedirlo,
   reemplaza todas las líneas y salta al final. Quien leía más arriba es
   arrastrado abajo.
2. **Solo se carga la primera página.** `session/log` pagina de a 200 líneas
   (`core/meltemid/src/server.rs:422`) y la vista nunca pide la segunda. Una
   sesión larga terminada enseña solo su comienzo, y una viva vuelve a sus
   primeras 200 líneas en cada recarga.
3. **La cabecera cambia de alto.** Admite dos filas (`flex-wrap`) y necesita
   casi el mismo ancho que tiene a 1200 px, así que pasa de una a dos según
   llegan sus piezas.
4. **La página puede quedar corrida de lado.** La barra de estado cede sus
   segmentos según el ancho de la ventana, aunque mide lo que deja la barra
   lateral; si desborda, cualquier `focus()` o `scrollIntoView()` desplaza el
   documento entero.
5. **El compositor crece al llegar la sesión** y la aplicación enseña Ajustes
   por un instante al arrancar.

## What Changes

- **El registro se lee una vez y solo se le añade.** La vista pide desde la
  línea que ya tiene, página a página, hasta el final. Los eventos en vivo
  avisan de que hay más y la vista lee lo que falta. Nada de lo mostrado se
  reemplaza.
- **La posición de lectura es del lector.** Quien está al final sigue al final
  aunque cambie el alto; quien lee más arriba no se mueve.
- **Cabecera de una fila** y barra de estado que cede por su propio ancho.
- **El documento no se desplaza**: ni de lado ni por enfoque.
- **El compositor nace con su alto** y el arranque no pasa por Ajustes.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `gui-shell`: + requisitos «El transcript se lee una vez y crece por el
  final», «La posición de lectura es del lector» y «La pantalla de sesión
  conserva sus medidas».

## Impact

- Archivos: `desktop/ui/src/lib/log-tail.ts` (nuevo, puro),
  `desktop/ui/src/lib/views/SessionDetail.svelte`,
  `desktop/ui/src/lib/components/StatusBar.svelte`,
  `desktop/ui/src/lib/stores.ts`, `desktop/ui/src/App.svelte`.
- El compañero móvil reutiliza esta vista y hereda el cambio.
- Costo: cada lectura hace que el daemon lea el archivo del registro completo.
  Las lecturas se agrupan; el design fija el ritmo y el smoke lo mide.

## Fuera de alcance

- El texto del transcript: ids de herramienta, JSON de reglas, tipos crudos.
  Es `conversacion-en-calma`, la siguiente de la tanda.
- Numerar los eventos en el contrato o leer el registro por posición en el
  daemon: mejoras posibles si el smoke mostrara que el costo importa.
