# compositor-con-memoria

> Vía completa: toca el compositor del escritorio y de la TUI, y puede tocar
> el contrato de la cola. Nace de la segunda lectura de Orca
> (`docs/research/comparativo-orca-2026-12-11.md`, brechas CP-1, CP-2 y CP-3).
> Paraguas: `segunda-lectura-de-orca`. Va después de `comandos-del-agente`,
> porque comparte su menú `/`.

## Why

El compositor es donde se empieza a trabajar, y hoy olvida todo:

- **Lo escrito y no enviado se pierde** al cambiar de pestaña o al cerrar. Una
  instrucción larga a medio escribir no sobrevive a mirar otra sesión.
- **No hay historial.** Repetir la instrucción de ayer es buscarla en el
  transcript y copiarla.
- **La cola es ciega.** Se puede encolar detrás del turno en curso, pero lo
  encolado no se puede corregir, reordenar ni retirar.
- **No se sabe si llegó.** Una instrucción enviada con la conexión caída no
  dice «no enviada» ni ofrece reintentar.
- **Las instrucciones que uno repite no tienen sitio.** «Arregla los checks de
  esta rama», «revisa esto contra la spec»: se reescriben cada vez.
- **Enter envía a medias a quien escribe con IME.** Con japonés, chino o
  coreano, Enter confirma la composición del carácter; ningún escenario cubre
  que no dispare el envío.

Orca tiene las cinco primeras. La sexta es un hueco que encontró la lente de
diseño y que excluye a usuarios enteros.

## What Changes

- **Borradores por sesión**: lo escrito y no enviado vuelve al volver a la
  pestaña y tras reiniciar el escritorio. Es estado de la interfaz, por
  máquina; no entra al registro de la sesión.
- **Historial de instrucciones**: con el compositor vacío, flecha arriba y
  abajo recorren las instrucciones ya enviadas en esa sesión, leídas del
  registro. En el escritorio y en la TUI.
- **La cola, a la vista**: cada instrucción encolada es una tarjeta que se
  edita, se reordena y se retira antes de entregarse, y «enviar todo junto»
  las funde en un solo turno. Reordenar tiene botones y teclado, no solo
  arrastre. Si la cola vive en el daemon, editarla es contrato y lo ofrecen
  las tres superficies.
- **Estados de entrega**: «enviando», «no enviada» con reintentar, y nunca se
  borra lo escrito cuando falla.
- **Responder citando**: seleccionar un tramo de un mensaje del agente lo
  inserta como cita en el compositor.
- **Instrucciones guardadas**: plantillas de texto de ámbito usuario, y de
  proyecto rotuladas como tales (son texto, no se ejecutan), con variables
  cerradas como la rama o la change activa. Se ofrecen en el menú `/` en su
  propio grupo, distinto de los comandos «del agente», y en la paleta.
- **Enter con IME**: mientras hay una composición en curso, Enter la confirma
  y no envía; el botón de enviar sigue ahí para teclados virtuales.

## Diseño

- Reordenar la cola por arrastre lleva alternativa de un solo clic y de
  teclado.
- El aviso «no enviada» es un error: se queda hasta que se reintenta o se
  descarta, y se anuncia sin mover el foco.
- La tarjeta en cola dice su estado con glifo y palabra.
- Los controles de cada tarjeta miden al menos 24 × 24 px; en el compañero,
  la cola de direcciones usa los objetivos táctiles de su lista.
- Los grupos del menú `/` llevan rótulo visible; la selección se recorre con
  flechas y se anuncia.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `gui-shell` y `tui-shell`: + borradores, historial, cola editable, estados
  de entrega, cita, instrucciones guardadas y la regla de IME.
- `acp-session`: solo si editar la cola exige contrato; lo decide el design.

## Impact

- Archivos: `desktop/ui/src/lib/views/SessionDetail.svelte`, `Home.svelte`,
  `ui-state.ts`, `tui/src/shell/`, `core/meltemid/` y `proto/` si la cola es
  del daemon, `docs/`.
- Cero dependencias nuevas.
- Riesgo: un borrador que reaparece en la sesión equivocada. Se liga al id de
  la sesión, y una sesión que ya no existe descarta el suyo.
- Riesgo: una plantilla de proyecto que confunda. Es texto que el usuario ve
  entero antes de enviar; nunca se envía sola.

## Fuera de alcance

- Adjuntar imágenes: `adjuntos-en-el-compositor`.
- Dictado: `dictado-del-sistema`.
- Modelo y esfuerzo en el compositor: `palancas-en-el-compositor`.
- Plantillas que ejecutan comandos: `abrir-con-lo-tuyo` es quien lanza
  herramientas, y solo de ámbito usuario.
