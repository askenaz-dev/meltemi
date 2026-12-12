# diagramas-a-la-vista

> Vía completa: una capacidad nueva del daemon, con su paridad. Implementa el
> requisito de `edit-surface` que añade el paraguas
> `la-familia-como-plataforma` (F4), por decisión del propietario del
> 2026-12-11: en el IDE los diagramas se ven y se revisan; se editan en
> Diagrams.

## Why

Un proyecto que usa Meltemi Diagrams tiene su diseño en archivos `.meltemi`,
junto al código y revisado como código. El IDE los trata como texto cualquiera:

- Abrir uno en el Editor muestra su fuente. Para verlo dibujado hay que salir
  a otra herramienta.
- La única imagen de un diagrama que el IDE sabe mostrar es la instantánea de
  una sesión con perfil de Forge.
- A Diagrams solo se llega a través de un perfil. Una sesión sin perfil no
  puede pedirle al agente que valide un dibujo, aunque `mdg` esté instalado y
  su servidor MCP local no pida cuenta ni red.

El diseño es la mitad de una spec. Un plano de control spec-driven que no
puede enseñar el diagrama del que parte una change está ciego de un ojo.

## What Changes

- **El daemon dibuja**: un método acotado a las raíces registradas y a los
  worktrees gestionados toma un `.meltemi` y devuelve su SVG y sus avisos de
  validación, ejecutando el `mdg` instalado. Con piso de versión, tiempo
  acotado y fila en `doctor`. Lo hace el daemon para que sirva también por
  túnel y al teléfono.
- **Se ve en el escritorio**: un `.meltemi` abre con su dibujo junto a su
  fuente; los avisos de validación van a su línea. El dibujo se vuelve a pedir
  al guardar, no en cada tecla.
- **En la TUI y el CLI**: la TUI muestra la validación y la referencia del
  dibujo y lo abre con lo del usuario; el CLI lo exporta a un archivo.
- **«Abrir en Diagrams»**: toda vista de un diagrama lleva al editor de
  Diagrams que el usuario tenga, como plantilla de apertura de
  `abrir-con-lo-tuyo`.
- **Diagrams sin perfil**: un proyecto puede declarar el servidor MCP local
  por carpeta de Diagrams, y entonces toda sesión lo recibe por el camino de
  `mcp-passthrough`, sin Forge y sin cuenta. La guía dice cómo instalar su
  skill.
- **Sin `mdg`, se dice**: la superficie explica qué falta y cómo obtenerlo, y
  el archivo sigue abriéndose como texto.

## Diseño

- El dibujo es una imagen con texto alternativo (nombre del diagrama y sus
  avisos); su descripción no depende del color.
- Reserva su espacio antes de llegar: nada salta cuando el SVG carga, y un
  dibujo que tarda muestra su esqueleto.
- Zoom y desplazamiento con teclado además de con puntero.
- Un error de `mdg` se queda a la vista con su causa y su remedio.
- Fuente y dibujo lado a lado caben en el panel sin desplazamiento horizontal
  de la página; en una ventana estrecha, se apilan.

## Capabilities

### New Capabilities

- `diagram-view`: qué dibuja el daemon, de dónde, con qué herramienta, con qué
  límites, y cómo lo enseña cada superficie.

### Modified Capabilities

- `edit-surface`: implementa «Los diagramas se ven y se revisan; se editan en
  Diagrams».
- `mcp-passthrough`: + el servidor local de Diagrams declarado por el
  proyecto.
- `gui-shell`, `tui-shell` y `cli-contract`: + la vista, la referencia y la
  exportación.

## Impact

- Archivos: `core/meltemid/` (módulo nuevo, junto a `forge.rs`),
  `proto/schemas/v1`, `core/meltemi-client/` (doctor), `tui/`,
  `desktop/ui/src/lib/views/Editor.svelte`, `desktop/src/fsops.rs`, `docs/`.
- Dependencias: ninguna. `mdg` es la herramienta del usuario, o la del paquete
  de Forge; el IDE la ejecuta y no la enlaza ni la descarga.
- Riesgo: un SVG no es inerte. Se muestra como imagen, nunca como marcado
  incrustado, y la política de contenido del webview no cambia.
- Riesgo: `mdg` necesita Node. Es un requisito de Diagrams, no del IDE, y
  `doctor` lo dice.

## Fuera de alcance

- Editar un diagrama en el IDE, embeber el lienzo o el visor.
- Cuentas, proyectos privados, publicar o sincronizar con el servicio de
  Diagrams: eso lo hace `mdg` con la sesión del usuario.
- PNG, PDF y vídeo: piden un navegador y FFmpeg; el IDE solo pide SVG.
- Comparar dos versiones de un diagrama: `revisar-el-diagrama`.
