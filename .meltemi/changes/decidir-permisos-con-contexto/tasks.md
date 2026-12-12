# Tareas

- [x] 1.1 Reconciliar los datos del compañero y bloquear decisiones duplicadas o caducadas.
- [x] 1.2 Mostrar contexto, estados traducidos y controles táctiles en Android.
- [x] 1.3 Enlazar la fila bloqueada al permiso e indicar el alcance de las cifras del escritorio.
- [x] 1.4 Validar la especificación, los casos de carrera y los recorridos del navegador.

La prueba `test:permissions-ui` monta el compañero y las vistas de escritorio
con IPC simulado en Chromium. Comprueba lectura fallida y reintento, contexto
y tamaño táctil, bloqueo de doble toque, descarte de una respuesta anterior,
y foco y aislamiento al abrir una petición desde una fila.
