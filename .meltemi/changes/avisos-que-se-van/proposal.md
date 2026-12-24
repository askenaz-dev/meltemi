# avisos-que-se-van

> Vía completa: cambia cómo avisan las cuatro superficies y deroga dos requisitos
> vivos que obligan a un aviso a quedarse hasta que alguien lo cierra. Nace del
> pedido del mantenedor del 19 de diciembre de 2026. Trae al frente la bandeja de
> avisos que `escritorio-que-recuerda` nombró como `bandeja-de-avisos`. Convive
> con `visto-y-pendiente` y con `companero-que-avisa-bien`, que conservan lo suyo.

## Why

El mantenedor lo pidió así: los avisos aparecen como una ventana pequeña en la
esquina inferior derecha, o en la superior derecha si se configura; viven diez,
quince o veinte segundos y se cierran solos; piden ir a la aplicación a
responder; y no quedan «atravesados en la pantalla» hasta pulsar la X.

Hoy pasa lo contrario, y está escrito que pase:

- **Un aviso de advertencia o de error no se va nunca.** `gui-shell` lo exige:
  «NO SHALL existir plazo alguno capaz de retirarlo». Solo el tono informativo
  caduca, a los seis segundos (`desktop/ui/src/lib/notices.ts`).
- **Los avisos ocupan sitio.** Son barras en el flujo de la ventana, entre la
  franja superior y la vista (`Notices.svelte`, montado en `App.svelte`). Tres
  avisos empujan la conversación hacia abajo.
- **La notificación del sistema no lleva a ningún sitio.** El escritorio la emite
  con el complemento de notificaciones, pero no registra ninguna acción: pulsarla
  no abre la sesión que espera. Su posición y su duración las decide el sistema.
- **No hay nada que configurar.** La preferencia `noticesEnabled` existe y ninguna
  pantalla la muestra. Si el sistema tiene las notificaciones bloqueadas, la
  aplicación lo sabe (`noticesBlocked`) y no lo dice, aunque la spec lo pide.
- **Un turno que termina no avisa.** Avisa un permiso, una compuerta y el final de
  la sesión. «Ya terminé, te toca» no.
- **El teléfono no muestra los vencimientos.** `Mobile.svelte` no monta los avisos:
  los que llegan al almacén compartido no se ven.
- **En el terminal no se van nunca.** La lista de avisos de la TUI no se vacía.

La razón de que un error se quedara era buena: que un vencimiento no se pierda
sin que nadie lo vea. Se conserva de otra forma. Lo que se va de la pantalla
queda en una bandeja, marcado como no visto, hasta que la persona lo mira.

## What Changes

- **Todo aviso flota en una esquina y se va solo.** Abajo a la derecha por
  defecto, arriba a la derecha como opción. Vive 10, 15 o 20 segundos, a elegir, o
  hasta que se cierre para quien lo necesite. Pasar el puntero o el foco por
  encima lo detiene.
- **Nunca tapa donde se escribe ni donde se decide.** Dentro de la ventana, la
  esquina inferior queda por encima del compositor.
- **Lo que se fue queda en la bandeja de avisos**, en la barra de estado, con su
  hora y un acceso a lo que nombra. Un error o un vencimiento sigue «no visto»
  hasta que se ve.
- **Fuera de la ventana, una ventana emergente propia.** Cuando Meltemi no está al
  frente, el aviso aparece en la esquina elegida de la pantalla, vive lo mismo y
  no roba el foco. Pulsarlo trae Meltemi al frente en la sesión que espera.
- **El aviso lleva a responder, no responde.** No se decide un permiso desde un
  aviso: se decide donde se ve lo que se aprueba.
- **Un turno que termina avisa**, si la sesión no está a la vista.
- **Ajustes › Avisos**: esquina, vida, qué avisa y por dónde, y un botón de prueba.
  Dice cuándo el sistema impide avisar y cómo arreglarlo.
- **El teléfono y el terminal siguen la misma regla**, cada uno en su forma.

## Capabilities

### Modified Capabilities

- `gui-shell`: avisos flotantes con vida, bandeja de avisos, su ajuste; el
  vencimiento y la versión nueva siguen la regla común.
- `attention-notices`: la ventana emergente del escritorio, el turno terminado como
  momento que avisa, y lo que hace pulsar un aviso.
- `tui-shell`: el aviso del shell caduca y queda en su lista.
- `mobile-companion`: el compañero muestra los avisos del almacén compartido.

## Impact

- `desktop/ui/src/lib/{notices.ts,attention.ts,stores.ts,ui-state.ts,messages.ts}`,
  `lib/components/{Notices.svelte,StatusBar.svelte,UpdateNotice.svelte}`,
  `lib/views/Settings.svelte`, `App.svelte`, `Mobile.svelte`.
- `desktop/src/` (la ventana emergente y su colocación), `desktop/src/uistate.rs`,
  `desktop/capabilities/`, `desktop/tauri.conf.json`.
- `tui/src/shell/{live.rs,render.rs}`.
- Sin RPC nueva y sin cambios en el daemon. Sin dependencias nuevas: la ventana
  emergente es una segunda ventana de Tauri.
- `docs/ux/design-system.md` («Signal priority», «Elevation»), guías en español e
  inglés.

## Fuera de alcance

- **Decidir desde el aviso.** Un botón «Permitir» en una ventana que aparece sola
  invita a aprobar sin leer.
- **Sonidos.** `visto-y-pendiente` ya los dejó fuera.
- **Avisos del sistema en Android.** El compañero no los tiene y con la aplicación
  suspendida no hay canal: es de `companero-que-avisa-bien` y de `primera-travesia`.
- **Marcas de «no visto» guardadas por el daemon, silenciar por sesión y la espera
  que junta ráfagas**: `visto-y-pendiente`. Aquí la bandeja vive en el cliente y se
  vacía al cerrarlo.
- **El banner de daemon inalcanzable.** No es un aviso: es el estado de la
  aplicación, y se queda mientras dure.
