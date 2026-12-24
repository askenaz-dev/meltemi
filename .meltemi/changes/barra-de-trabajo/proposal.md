# barra-de-trabajo

> Vía completa: cambia el armazón de la ventana del escritorio, retira dos
> requisitos vivos y añade un verbo al registro de proyectos (§4). Nace del análisis
> `docs/research/replanteo-sesiones-y-flota-2026-12-18.md` (secciones 1.6, 2 y 4) y
> del pedido del mantenedor de acercar la interfaz a la de Orca. Depende de
> `conversacion-que-continua`, que da la unidad que la barra lista. Los avisos son
> de `avisos-que-se-van` y el panel de la sesión, de `paneles-a-un-gesto`.

## Why

En el video del 18 de diciembre, la conversación empieza a media pantalla. Antes de
ella hay seis franjas: el menú, la barra superior, los avisos, las pestañas, la
cabecera de la sesión y la fila de participantes. Cada cambio añadió la suya.

La barra lateral reparte su alto entre dos cosas que compiten: la lista de destinos
(Compositor, Sesiones, Proyecto, Permisos, Flota, Uso y Editor) y el árbol de proyectos.
El árbol, que es lo que se usa para trabajar, queda en lo que sobra. Dentro de cada
proyecto, las sesiones van en cuatro cubetas con cabecera, y además hay una sección
«Abiertas» que repite las pestañas.

Otras cosas que el video mostró:

- **«Proyecto» no es el proyecto.** Es la vista del método (specs y changes). En una
  carpeta sin `.meltemi/` dice «Este directorio no es un proyecto Meltemi» y ofrece
  «Proponer un cambio» a quien solo quería ver su carpeta.
- **Los proyectos borrados siguen ahí**, cada uno con «raíz ausente» y un párrafo.
  El registro conserva carpetas temporales de pruebas de agosto.
- **«Nueva sesión» está arriba a la derecha**, lejos de la lista en la que aparecerá.

Orca, Codex y Claude Code coinciden en la misma forma: a la izquierda, los proyectos
con sus conversaciones; arriba, casi nada; y la conversación desde el borde.

## What Changes

- **La barra lateral es de los proyectos y sus conversaciones.** Arriba, «Nueva
  conversación». Debajo, el árbol, que ocupa todo el alto.
- **Cada conversación es una fila de dos líneas**: estado y título; agente,
  configuración y edad o lo que espera. Las filas se ordenan por lo que piden, sin
  cabeceras de cubeta. Solo «En pausa» es un grupo, plegado a las más recientes.
- **Los destinos pasan a un riel al pie de la barra**: Conversaciones, Método,
  Permisos, Flota y Uso, con icono y palabra. Ajustes y la identidad, debajo.
- **Una sola franja arriba.** El menú, la búsqueda y el indicador de permisos
  comparten una fila. La barra superior desaparece. La conversación empieza a menos
  de 120 px del borde de la ventana.
- **«Proyecto» pasa a llamarse «Método»**, y solo está en el riel cuando el proyecto
  activo lleva `.meltemi/`.
- **Los proyectos sin carpeta van a un grupo plegado**, con «Reubicar» y «Olvidar».
  Reubicar conserva el historial.
- **La sección «Abiertas» sale de la barra.** El árbol marca qué conversación está
  abierta, y la tira de pestañas sigue gobernándolas.

## Capabilities

### Modified Capabilities

- `gui-shell`: las tres zonas, el árbol, el riel, la franja única y los nombres.
- `project-registry`: reubicar un proyecto conservando su historial.
- `cli-contract`: el verbo de reubicar.
- `tui-shell`: los nombres de las vistas.
- `mobile-companion`: la lista de conversaciones con la misma fila y el mismo orden.

## Impact

- `desktop/ui/src/App.svelte`, `lib/components/{Sidebar,DesktopMenu,TopBar,
  StatusBar,SessionTabs}.svelte`, `lib/{registry,ui-state,nav-split,messages}.ts`,
  `desktop/src/uistate.rs`, `desktop/tests/scenarios_shell.rs`.
- `proto/` y `core/meltemid/src/projects.rs` (`project/relocate`), `tui/`.
- `docs/ux/design-system.md` («Shell architecture»), que hoy describe otra barra.
- Sin dependencias nuevas.

## Fuera de alcance

- Los avisos y su bandeja: `avisos-que-se-van`.
- El panel de la sesión y la cabecera en una fila: `paneles-a-un-gesto`.
- Las pestañas que vuelven al arrancar: `escritorio-que-recuerda`.
- Arrastrar conversaciones entre proyectos, fijar conversaciones y carpetas de
  conversaciones. Propuesta futura.
- Un tema o una tipografía nuevos. Mandan los tokens de `design-system/`.
