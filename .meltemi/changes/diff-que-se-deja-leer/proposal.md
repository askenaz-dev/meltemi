# diff-que-se-deja-leer

> Vía rápida: mandos de lectura sobre el diff que ya existe; solo cliente.
> Nace de la segunda lectura de Orca
> (`docs/research/comparativo-orca-2026-12-11.md`, brecha RV-1). Paraguas:
> `segunda-lectura-de-orca`. Prepara el terreno de `anotar-el-diff`.

## Why

En revisión Meltemi va por delante en lo que importa: diff por hunk y fusión
por archivo en el tablero de carrera, donde Orca solo opera por archivo
entero. Pero leer un diff grande en Meltemi cuesta más de lo que debería:

- Solo hay vista unificada; un cambio de firma se lee mejor lado a lado.
- Un reformateo llena la pantalla de líneas que solo cambian espacios.
- El contexto sin cambios ocupa lo mismo que el cambio.
- Un archivo generado de veinte mil líneas se carga entero y congela la vista.
- En una calle con treinta archivos no hay forma de saber cuáles ya se
  miraron.

Revisar es el verbo que Meltemi quiere que la persona ejerza. Tiene que ser
cómodo.

## What Changes

- **Lado a lado o unificado**, elegido por el usuario y recordado.
- **Ignorar cambios de espacios** y **plegar lo que no cambió**, con el número
  de líneas plegadas a la vista y un gesto para abrirlas.
- **Guarda del diff enorme**: por encima de un umbral de líneas, el archivo
  muestra su resumen y pide un gesto para cargar; lo binario y lo que excede
  el tope lo dicen con palabras.
- **«Visto» por archivo**: una marca que el revisor pone y que se pierde sola
  cuando el diff de ese archivo cambia. La cabecera de la calle dice «12 de 30
  vistos».
- **Teclado**: hunk siguiente y anterior, archivo siguiente y anterior, marcar
  visto.
- **La TUI**, lo que le cabe: ignorar espacios, plegar, la marca de visto y
  los mismos saltos.

## Diseño

- Añadido y quitado se distinguen por signo y por columna, no solo por color;
  los pares de color del diff entran en la tabla de contraste.
- En lado a lado, cada columna se desplaza junta; no hay desplazamiento
  horizontal de la página.
- Los mandos son controles con etiqueta y estado; su elección persiste.
- Las líneas largas se parten o se desplazan dentro de su columna, a elección,
  sin romper la rejilla.
- La marca de visto mide al menos 24 × 24 px y tiene su tecla.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `gui-shell`: + los mandos de lectura sobre «Revisión de diffs línea a
  línea».
- `tui-shell`: + los que le caben.

## Impact

- Archivos: `desktop/ui/src/lib/diff.ts`, `views/Review.svelte`,
  `ui-state.ts`, `tui/src/shell/`.
- Cero dependencias, cero RPC.
- Riesgo: que ignorar espacios esconda un cambio que importa (Python, YAML).
  El mando dice que está activo mientras lo está, y la fusión siempre opera
  sobre el diff real.

## Fuera de alcance

- Comentar una línea y devolvérsela al agente: `anotar-el-diff`.
- Diff de imágenes.
- Editar dentro del diff: la edición utilitaria vive en el Editor, acotada por
  `edit-surface`.
- Un grafo de commits, o preparar por hunk en el índice de git.
