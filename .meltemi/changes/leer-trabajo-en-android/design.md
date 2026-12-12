# Diseño

- Usar el registro `session/log` y el plegado compartido de conversaciones.
  Presentar una ventana corta reciente, traducir los estados y actualizar desde
  el daemon. Conservar el borrador por sesión durante la navegación.
- Usar `worktree/diff` para la tarea y seleccionar el competidor por la ruta
  que declaró el daemon. Reutilizar el parser del escritorio.
- La lista y el detalle comparten la selección del proyecto. Atrás vuelve
  al elemento abierto y recupera el desplazamiento y el foco. El fragmento
  tiene nombre de archivo y marcas de adición y borrado que no dependen del color.
- Los datos no cruzan a un editor. No se añade un transporte ni un método
  del daemon.
