# Diseño

## Contexto

La propuesta viene de la sesión «Meltemi Reborn!» de REA y del PR #22. El coordinador
es una sesión explícita de Claude Code en un proyecto. Codex y Claude Code pueden
ser trabajadores. El rol está disponible desde cualquier proyecto Git del IDE.

## Decisiones

- Abrir el coordinador por `lead/start` y usar la resolución de Flota para elegir
  el agente y su cuenta. Una sesión corriente no recibe el servidor interno.
- Reusar el despacho y los worktrees del daemon para los trabajadores. La base
  Git queda fija cuando se inicia el coordinador. El trabajador usa el proxy de
  permisos en modo manual. Sus cambios quedan en su calle, sin integración automática.
- El servidor MCP por stdio expone delegar, consultar resultados y preguntar a la
  persona. Su autorización efímera se hereda en el entorno de la sesión coordinadora
  y se limita a una sola sesión. Las herramientas no exponen decisiones de permisos.
- La primera entrega permite un nivel de trabajadores, dos simultáneos y tres
  despachos para un mismo identificador de tarea. El buzón se guarda como eventos
  en el registro del coordinador. Un turno de un trabajador entrega su respuesta
  final como datos para revisión. Detener el trabajo solicita la cancelación de los
  procesos y el estado queda pendiente hasta recibir el resultado.
- Reusar el enlace de suscripciones de Flota, con una acción directa por proveedor
  en el escritorio. Para otros agentes se puede introducir la variable que el
  proveedor documenta para aislar su directorio. La CLI oficial inicia sesión
  en el contexto correspondiente.
- El inicio lista los coordinadores activos de todos los proyectos. Cada
  coordinador recibe un solo proyecto y usa su base Git fija. En la sesión se
  muestran las peticiones pendientes del trabajador y se puede abrir su registro.
- El despacho usa una calle limpia. La preparación mediante scripts de
  confianza, las cotas configurables y el vínculo a tareas de un cambio
  quedan en la propuesta para la siguiente entrega.

## Verificación

Verificar el transporte, la autorización y las cotas sin cuentas. Ejercer el
despacho real con agentes de prueba y comprobar las cuentas revocables por separado.
