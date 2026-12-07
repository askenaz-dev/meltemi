# Design — markdown-que-se-lee

## Decisions

### D1 — Un árbol de datos, nunca HTML

`markdown.ts` devuelve bloques y piezas de texto, y `Markdown.svelte` los dibuja como
elementos. No hay `{@html}`, así que no hay nada que sanear: una etiqueta escrita en un
mensaje sale como las letras que la forman. El anidamiento tiene un tope; pasado él, el
texto se muestra como llegó.

### D2 — El analizador que el editor ya usa

`@lezer/markdown` 1.7.2 ya está en el lockfile y en el paquete de la interfaz, por
`@codemirror/lang-markdown`. Declararla directa no instala nada ni engorda el instalador,
y fija la versión que se usa (constitución §10). Entiende CommonMark y las tablas, y
tolera texto a medias, que es como llega un mensaje en vivo. Escribir un subconjunto
propio sería más código que mantener y peor lectura.

### D3 — Los saltos de línea del agente se respetan

Un salto simple no separa párrafos en Markdown, pero los agentes lo usan para separar
líneas. Se conserva el salto y se descarta la sangría.

### D4 — Lo que solo parece sintaxis se deja como está

`lista[0]` es un enlace a ninguna parte para el estándar. Sin dirección, se muestra como
se escribió.

### D5 — Copiar no avisa arriba

El botón de copiar lo dice en sí mismo. Un aviso empujaría la pantalla.

## Risks / Trade-offs

- Cada fragmento vuelve a analizar su mensaje: unos 40 ms por cada 50 000 caracteres.

## Migration / Rollout

Solo presentación. Sin migración.
