# Design — aviso-de-version-en-calma

## Decisions

### D1 — El reloj pregunta al host, y el host decide

Cada hora la superficie repite la misma pregunta que hace al abrir. El host contesta
de memoria mientras no haya pasado un día o la consulta esté apagada, así que la
regla de «como mucho una al día» sigue en un solo sitio. Una hora basta para que un
equipo que despierta de una suspensión se entere el mismo día.

### D2 — El reloj abre la tarjeta y nunca la cierra

La respuesta de memoria no trae en `notice` lo que ya se descartó. Si el reloj
asignara «hay aviso» a la tarjeta, cerraría la que el usuario acabara de abrir desde
la píldora. Solo abre.

### D3 — La tarjeta muestra lo aplicable, no lo no descartado

La píldora y la tarjeta leen lo mismo: las filas del informe con una versión más nueva
que se aplica desde la app. `notice` queda para decidir si la tarjeta se abre sola.

### D4 — La píldora vive en la barra de estado

Es texto y control, como los demás segmentos. Dice la versión con palabras, no con un
punto de color. Cuando no hay nada que aplicar no existe.

### D5 — La tarjeta cambia de esquina

Abajo a la derecha están el botón de enviar, el de cancelar y las opciones de un
permiso. Mientras la tarjeta solo salía al abrir, daba igual; ahora puede llegar a
mitad de un turno. Pasa a la esquina superior derecha, bajo la barra: tapa un rato las
acciones de la cabecera y nunca dónde se escribe o se decide.

## Risks / Trade-offs

- Quien buscaba el botón no lo encontrará. Ayuda conserva la entrada con el mismo
  nombre.
