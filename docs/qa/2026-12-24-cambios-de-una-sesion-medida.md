<!-- SPDX-License-Identifier: Apache-2.0 -->
# Medida — los cambios de una sesión (2026-12-24)

`paneles-a-un-gesto` 2.1. El diseño (D3) promete listar lo que cambió en la carpeta de
una sesión desde su punto de restauración y dejó tres cosas sin verificar. Aquí están
medidas, antes de escribir el daemon.

Windows 11, git 2.54.0.windows.1, con otras compilaciones en marcha en el mismo equipo.
Repositorios de prueba creados para la medida, en una carpeta temporal: ningún proyecto
real, ningún daemon, ningún agente y nada de red. El guion que lo repite es
`scripts/measure-session-changes.mjs`; los tiempos son la mediana de cinco pasadas.

## Qué contiene el punto de restauración

El guion toma el punto con los mismos comandos que `core/meltemid/src/checkpoints.rs`:
un índice auxiliar sembrado con `HEAD`, `git add -A` sobre él y un commit sin rama bajo
`refs/meltemi/checkpoints/`. Antes de tomarlo, la carpeta tenía lo que una persona deja
a medias.

| Lo que había en la carpeta | ¿Está en el punto? |
| --- | --- |
| Un archivo sin seguimiento, y otro dentro de una carpeta sin seguimiento | **Sí** |
| Una edición sin preparar | Sí, con el contenido de la carpeta |
| Un archivo preparado y vuelto a editar | Sí, con el contenido de la carpeta, no el del índice |
| Un archivo borrado en la carpeta | No: el punto lo da por borrado |
| Lo que el proyecto ignora (`build/`, `*.log`) | No |
| El índice auxiliar del propio daemon y su cerrojo (`.meltemi/checkpoints/index-…`) | **Sí**, los dos |
| El registro de puntos (`.meltemi/checkpoints/registry.jsonl`) | No: se escribe después |

El índice de la persona, `HEAD`, las ramas y el stash quedaron byte por byte como
estaban. Lo único que se escribe en el repositorio son los objetos del punto y su
referencia.

**Un archivo nuevo aparece como añadido.** Es lo que D3 necesitaba: como el punto
incluye lo que no tenía seguimiento, lo que no está en él es nuevo desde entonces, y lo
que estaba sin seguimiento y cambió es una modificación con su diff.

## Cuánto cuesta comparar

Después del punto, la «sesión» edita tres archivos (uno de ellos sin seguimiento),
añade dos, borra uno, mueve otro y deja un binario y una salida ignorada.

| Camino | 800 archivos (1 MB) | 50 000 archivos (82 MB) | ¿Lista lo que cambió? |
| --- | --- | --- | --- |
| `git status`, para tener la escala | 69 ms | 84 ms | — |
| `git diff <punto>` con el índice de la persona | 134 ms | 146 ms | **No** |
| Índice privado leído solo del punto | 493 ms | 6 007 ms | Sí |
| Índice privado que parte de una **copia** del de la persona | **294 ms** | **508 ms** | Sí |
| El diff de un archivo, con el índice privado ya hecho | 44 ms | 56 ms | — |

- **`git diff <punto>` no sirve.** No ve lo que no tiene seguimiento, así que un archivo
  nuevo no aparece; y da por borrado lo que el punto contiene y el índice de la persona
  no, aunque siga en la carpeta. Además puede refrescar el índice de la persona.
- **Hace falta un índice que no sea el de la persona.** git compara una carpeta contra
  un índice. Uno privado, en los datos del daemon y fuera del repositorio, con el árbol
  del punto (`read-tree`), deja a `diff-files` decir lo modificado y lo borrado y a
  `ls-files --others` lo nuevo, con las reglas de ignorados del proyecto.
- **Partir de una copia es doce veces más barato en un repositorio grande.** Un índice
  leído solo del punto no conoce la fecha de ningún archivo y los lee todos: 5,7 de los
  6 segundos. Si parte de una copia del de la persona, `read-tree --reset` conserva las
  fechas de lo que coincide y solo se lee lo que difiere. Los 508 ms se reparten en
  copiar y leer el árbol (202), refrescar (98), comparar (67) y buscar lo nuevo (135).
- **Nada cambia al comparar.** Alrededor de todas las pasadas, el índice de la persona,
  `HEAD`, las ramas, el stash, la salida de `git status` y la cuenta de objetos son los
  mismos, y en la carpeta de los índices privados no queda nada.

## Lo que sale de aquí

D3 se sostiene: se compara contra el punto que el daemon ya toma. Con tres precisiones
que el daemon tiene que cumplir:

1. Comparar por un índice privado que parte de una copia, nunca con `git diff <punto>`
   ni con el índice de la persona. Sin `add`, sin `stash`, sin `checkout`.
2. Dejar fuera lo que el propio daemon escribe en el proyecto (`.meltemi/checkpoints/`,
   `.meltemi/worktrees/`, `.meltemi/edits/`). Sin eso, toda sesión mostraría dos
   archivos borrados y uno nuevo que nadie tocó.
3. Como comparar cuesta lo que `git status`, no un recorrido del proyecto, los topes no
   son de tiempo sino de lo que se envía:

| Tope | Valor | Al pasarlo |
| --- | --- | --- |
| Archivos en una respuesta | 2 000 | Se corta y dice cuántos había |
| Diff de un archivo | 256 KiB | Se corta al final de una línea y lo dice |
| Largo de una línea de diff | 2 000 caracteres | Se corta, se marca y cuenta como corte |
| Lectura de un archivo nuevo para contar sus líneas | 4 MiB | Se lista sin cuentas |
| Lectura total para contar archivos nuevos | 64 MiB por respuesta | Los siguientes van sin cuentas |
| Archivos nuevos que se comparan con los borrados para reconocer un movimiento | 256 | Los demás son añadidos |

## Lo que se encontró y no es de este cambio

- **El punto contiene el índice auxiliar del daemon y su cerrojo.** `checkpoints.rs` los
  crea dentro del proyecto y `git add -A` los recoge. Volver a ese punto los
  resucitaría en la carpeta. Aquí solo se dejan fuera de la comparación; arreglar dónde
  vive ese índice es de `checkpoints-rollback`.
- **Tomar el punto lee el proyecto entero**: 433 ms con 800 archivos y 13,9 s con
  50 000, antes del primer turno. Es el mismo motivo: su índice auxiliar no parte de una
  copia. La misma idea de esta nota lo abarataría.

## Lo que no se midió

- macOS ni Linux, ni un disco de red.
- Un repositorio con índice partido, índice disperso, monitor del sistema de archivos o
  filtros como LFS. El daemon los desactiva para sus llamadas donde git lo permite; un
  filtro `clean` corre al leer un archivo cambiado, como con `git status`.
- Un proyecto que es una subcarpeta de un repositorio mayor.
- El coste con cientos de archivos nuevos grandes: lo acotan los topes de lectura.
