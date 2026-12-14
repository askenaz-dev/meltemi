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
- La configuración de usuario fija profundidad (1 a 3), concurrencia por
  coordinador (1 a 8) e intentos por tarea (1 a 8). Los valores iniciales son
  1, 2 y 3. Los trabajadores de Claude Code pueden recibir una autorización
  propia para subdelegar. El árbol completo tiene un máximo de 24 trabajadores.
- El buzón persiste en el registro del coordinador. El texto de un resultado
  es un dato para revisión. Detener permite solicitar la salida del coordinador
  y, opcionalmente, la de sus trabajadores. El estado se afirma con la salida.
- Reusar el enlace de suscripciones de Flota, con una acción directa por proveedor
  en el escritorio. Para otros agentes se puede introducir la variable que el
  proveedor documenta para aislar su directorio. La CLI oficial inicia sesión
  en el contexto correspondiente.
- El inicio lista los coordinadores activos de todos los proyectos. Cada
  coordinador recibe un solo proyecto y usa su base Git fija. En la sesión se
  muestran las peticiones pendientes del trabajador y se puede abrir su registro.
- La referencia opcional de un despacho se resuelve sobre el commit base. Debe
  nombrar una tarea de `tasks.md` y puede enlazar requisitos del cambio o de la
  especificación vigente. El commit recibe los tráileres existentes y el
  checklist queda disponible para revisión humana.
- `[worktree-setup]` declara un comando y rutas Git-ignoradas. Aprobar en
  escritorio, TUI o CLI fija el proyecto y el commit exacto en la configuración
  local. Hasta 16 archivos y 16 MiB pueden copiarse sin enlaces ni sobrescritura.
  La preparación se ejecuta antes del primer turno y se registra por etapa.
  Un rechazo informa el código de salida para evitar persistir valores
  sensibles que el script pueda imprimir.
- Ambos clientes muestran el árbol jerárquico y abren las sesiones de trabajador.
  La bandeja identifica su coordinador con datos del daemon.

## Verificación

Verificar el transporte, la autorización y las cotas sin cuentas. Ejercer el
despacho real con agentes de prueba y comprobar las cuentas revocables por separado.
