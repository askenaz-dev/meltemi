<!-- SPDX-License-Identifier: Apache-2.0 -->
# Revisión independiente — reglas-de-un-repositorio-ajeno (2026-12-25)

Otra sesión, sin leer el diseño ni la propuesta, intentó que una regla `allow` de un
repositorio rija sin que la persona la acepte, o que una aceptación cubra más de lo que
se vio. Escribió 18 pruebas contra el motor, en Windows. Cubre la tarea 3.1.

**No encontró ninguna forma.** Las 18 pruebas pasan y quedan en la suite, en
`core/meltemid/tests/reglas_review.rs`.

## Lo que aguantó

| Ataque | Lo que se probó |
| --- | --- |
| Una regla casi igual a una aceptada | Mayúsculas, espacios, un espacio doble, sin herramienta, `exact`: cada cambio espera. Un prefijo aceptado concede sus argumentos y no un comando vecino |
| Reordenar o añadir | Reordenar no cambia lo que rige; una regla nueva espera |
| Una regla amplia | No rige hasta que se acepta |
| Escribir la aceptación | Editar, borrar, mover, `..`, barras, mayúsculas, un punto final, `::$DATA`, `\\?\`, mover o borrar la carpeta: sellado en todos los modos, también en «Sin preguntas». Un comando o un argumento que la nombra pregunta. Una herramienta interna marcada que la nombra, como ruta o como mención, también |
| La huella | Una huella vieja se rechaza y no acepta nada; la de otro proyecto también, porque la raíz entra en ella |
| Otra ruta | Una copia en otra carpeta espera por su cuenta; un carril usa la aceptación de su proyecto y no su propio archivo |
| Retirar | Rige desde la petición siguiente |
| Crear una regla al decidir | Acepta solo esa regla; una entrada fantasma no concede nada |
| Actualizar | Toda regla `allow` que regía queda esperando y marcada como nueva |
| La superficie | La pista de la regla que esperaba coincide con lo que aceptar concedería; no hay pista para un archivo sellado |

## Lo que señaló, sin ser una forma de saltarse la aceptación

- **El daemon no sabe quién acepta.** `permission/accept-rules` comprueba la raíz y la
  huella, no qué cliente lo pide. Que el teléfono no acepte reglas (P3) es una regla de
  su pantalla, no del daemon: un cliente que hable el contrato por el puente remoto
  podría aceptar. La confirmación de una regla amplia también vive solo en las
  pantallas. El daemon no puede distinguir hoy un cliente de otro con algo que el
  cliente no pueda decir de sí mismo; queda como propuesta futura,
  `aceptar-desde-el-equipo`.
- **Una regla aceptada del proyecto pesa más que un `deny` global de la persona.** Es la
  precedencia de siempre (proyecto sobre global) y la spec `gui-shell` lo dice. Solo se
  alcanza aceptando. Se anota porque contradice la frase «un `deny` escrito siempre
  gana» cuando el `deny` es global y el `allow`, del proyecto aceptado.

## Lo que no se atacó

- El enlace duro a la carpeta de aceptaciones en Windows: la comprobación es de Unix.
  Crear ese enlace es en sí una escritura sellada, así que no se pudo construir.
- Los caminos de Unix (enlaces simbólicos, `nlink`) y la distinción de mayúsculas de
  Linux.
- Un cliente real por el puente remoto.
