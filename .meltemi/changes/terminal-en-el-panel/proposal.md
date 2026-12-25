# terminal-en-el-panel

> Vía completa: dos dependencias nuevas que justificar (§10) y una postura escrita
> que se revierte. Nace del pedido del mantenedor del 19 de diciembre de 2026.
> Depende de `paneles-a-un-gesto`, que trae el panel donde vive. **Sustituye la
> enmienda de rumbo de `abrir-con-lo-tuyo`**, que declaraba la terminal integrada
> como algo que Meltemi no hace y que nunca se firmó.

## Why

El mantenedor pidió un menú que abra una terminal junto a la conversación, «como lo
tiene Codex o Claude Code». Es lo que se hace decenas de veces al día mientras un
agente trabaja: correr las pruebas, mirar `git status`, levantar el servidor. Hoy
eso obliga a salir de Meltemi a otra ventana y volver.

En septiembre se propuso lo contrario. `abrir-con-lo-tuyo` quiso dejar escrito, en
el rumbo de producto, «ni una terminal integrada: la terminal es la del usuario, y
Meltemi la abre donde hace falta». La razón era que Orca trae una terminal con
divisiones infinitas y Meltemi no es un editor de propósito general. Esa enmienda
no llegó a firmarse ni a aplicarse: `rumbo/product.md` no la contiene.

Las dos cosas caben si se separa lo que aquella propuesta mezclaba. Lo que no
quiere el rumbo es un entorno de terminales, con divisiones, sesiones remotas y
perfiles. Lo que se pide es una terminal pequeña, del usuario, al lado de la
conversación. La frontera que de verdad importa es otra y se conserva entera: **el
agente no usa esta terminal**. Lo que el agente ejecuta sigue pasando por el proxy
de permisos; lo que la persona teclea aquí es suyo.

## What Changes

- **Una pestaña «Terminal» en el panel lateral del escritorio**, con el shell de la
  persona, abierta en la carpeta de la sesión. Se abre con Ctrl+` o desde el menú
  «+».
- **Es de la persona, no del agente.** Lo que se escribe no pasa por los permisos ni
  queda en el registro de la sesión, y la pestaña lo dice la primera vez. Ni el
  daemon ni el agente pueden escribir en ella ni leerla.
- **Vive en la aplicación de escritorio, no en el daemon.** El daemon no gana
  ninguna capacidad, así que no nace deber de paridad ni llega nada nuevo al
  teléfono.
- **Lo que la persona elige puede ir a la conversación.** «Enviar al compositor»
  pega la selección como una cita, sin enviarla.
- **Varias terminales, con tope.** Cada una es una pestaña del panel. Se cierran con
  la ventana; nada de lo que muestran se guarda en disco.
- **El shell se elige en Ajustes**, con un valor por plataforma. Nunca se lee de un
  proyecto.
- **`abrir-con-lo-tuyo` conserva sus dos plantillas** («Abrir PR con…» y «Abrir
  terminal aquí», que abre la terminal de la persona fuera de Meltemi) y pierde su
  enmienda de rumbo.

## Capabilities

### Modified Capabilities

- `gui-shell`: la terminal del panel, su frontera con el agente y su ajuste.

## Impact

- `desktop/src/` (un módulo nuevo que lanza el shell en un pseudoterminal),
  `desktop/Cargo.toml`, `desktop/capabilities/`.
- `desktop/ui/` (la pestaña, el emulador y su tema), `desktop/ui/package.json`.
- **Dependencias nuevas**: una biblioteca de pseudoterminal en Rust y un emulador de
  terminal para la webview. El design las nombra y las justifica.
- `.meltemi/changes/abrir-con-lo-tuyo/proposal.md` (se retira su enmienda) y el
  pendiente 6 de `docs/plan-de-cambios.md`.
- Sin RPC, sin cambios en el daemon, en la TUI ni en el teléfono.

## Fuera de alcance

- **Que el agente use la terminal**, la lea o reciba su salida sin un gesto de la
  persona. Es la frontera del cambio, no una limitación temporal.
- **Divisiones, perfiles, sesiones SSH y multiplexado.** Para eso está la terminal
  de la persona, que «Abrir terminal aquí» abre.
- **Una terminal en el daemon**, que sobreviva al cierre de la ventana o se vea
  desde el teléfono. Sería una consola remota por el puente, que es una autoridad
  nueva para un dispositivo y no se pide.
- **Guardar el historial o la salida.** Puede contener secretos.
- Enlaces a `archivo:línea` que abren la pestaña Archivos. Propuesta futura.
