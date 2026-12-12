# Tareas

- [x] 1.1 Abrir una sesión, leer la actividad reciente y conservar el borrador al volver.
- [x] 1.2 Leer el diff de una calle por archivo y fragmento con navegación de retorno.
- [x] 1.3 Validar las rutas, las respuestas tardías y los estados vacíos o de error.
- [x] 1.4 Abrir el permiso de la sesión y pedir confirmación antes de reemplazar una huella SSH.

`test:permissions-ui` cubre el registro reciente, el aislamiento de borradores,
la vuelta con foco, la selección de archivo y fragmento, la adopción con
confirmación y la cancelación del reemplazo de la huella. Usa IPC simulado.
