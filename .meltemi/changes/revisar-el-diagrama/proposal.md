# revisar-el-diagrama

> Vía completa: lleva a Revisión la comparación de un diagrama como diagrama.
> Paraguas: `la-familia-como-plataforma` (F6). Depende de
> `diagramas-a-la-vista` y de `diff-que-se-deja-leer`.

## Why

Cuando un agente cambia un `.meltemi`, Revisión enseña su diff de texto:
líneas de `place`, de `route`, de `style`. Sirve para ver que algo cambió y
casi nada para ver **qué** cambió en el diseño. Mover una caja son seis líneas;
quitar un componente entero son dos.

Diagrams ya sabe comparar dos versiones de un diagrama: dice qué elementos se
añadieron, se quitaron, se renombraron o cambiaron, por su identificador, y
dibuja el antes y el después con los cambios marcados. Ignora comentarios y
formato. El IDE no lo usa.

Revisar es el verbo central de Meltemi, y el diseño es lo que más se beneficia
de revisarse con los ojos. Ningún otro plano de control enseña el cambio de
arquitectura que un agente propone como un antes y un después.

## What Changes

- **El antes y el después, dibujados**: en Revisión, un `.meltemi` que cambia
  en una calle muestra sus dos dibujos, con el punto de partida de la calle
  como base, además de su diff de texto. Lo produce el daemon con el `mdg`
  instalado.
- **La lista de cambios por elemento**: añadido, quitado, renombrado,
  cambiado, cada uno con su identificador; elegir uno lo señala en los dos
  dibujos y lleva a su línea en el diff.
- **Lo que no cambió el diseño, se dice**: un cambio que es solo formato o
  comentarios lo declara en una línea, sin dibujos.
- **Nota sobre un elemento**: una nota de revisión puede anclarse a un
  elemento del diagrama, y viaja al agente con su identificador en el mismo
  lote de `anotar-el-diff`.
- **TUI y CLI**: la lista de cambios por elemento; los dibujos se abren con lo
  del usuario.
- **Compañero**: en Revisar, las dos imágenes y la lista, de solo lectura.

## Diseño

- Antes y después lado a lado en pantalla ancha y uno sobre otro en estrecha,
  sin desplazamiento horizontal de la página.
- Añadido, quitado y cambiado se distinguen por forma y por palabra, no solo
  por color, en los dibujos y en la lista.
- La lista es la alternativa textual de la comparación: todo lo que dicen los
  dibujos lo dice ella, y se recorre con el teclado.
- Los dos dibujos reservan su espacio y llegan con esqueleto; un diagrama
  enorme pide un gesto antes de cargarse, como el diff enorme.
- Zoom sincronizado entre los dos, con controles visibles además de gestos.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `diagram-view`: + comparar dos versiones de un diagrama.
- `gui-shell`: + la comparación sobre «Revisión de diffs línea a línea».
- `tui-shell`, `cli-contract` y `mobile-companion`: + la lista y las imágenes.

## Impact

- Archivos: `core/meltemid/` (junto al módulo de `diagramas-a-la-vista`),
  `proto/schemas/v1`, `tui/`, `desktop/ui/src/lib/views/Review.svelte`,
  `desktop/ui/src/lib/diff.ts`, las vistas del compañero.
- Cero dependencias nuevas.
- Depende de Diagrams para dos cosas, nombradas en el paraguas: la forma de la
  salida JSON de `mdg review` con su versión, y poder comparar contra el punto
  de partida de una calle si este no es una revisión de git alcanzable.
- Riesgo: que la comparación tarde en un diagrama grande. Se pide a demanda
  por archivo, con tiempo acotado y cancelable.

## Fuera de alcance

- Aceptar o rechazar un cambio por elemento: la fusión sigue siendo por
  archivo y por hunk de texto.
- Editar el diagrama para corregirlo: se abre en Diagrams.
- Comparar contra versiones guardadas en la cuenta de Diagrams.
