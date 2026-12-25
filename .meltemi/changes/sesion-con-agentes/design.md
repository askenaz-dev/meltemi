# Diseño de la sesión con agentes

## D1. Trabajo y participantes

El escritorio conserva grupos ordenados de identificadores en el estado local de la interfaz. Un trabajo tiene un título estable y uno o más participantes. Cada participante es una conversación ACP con registro, proceso, perfil y permisos independientes. El estado del grupo deriva de los participantes disponibles. Un proceso terminado deja su historial accesible. La lista de trabajos recientes muestra una entrada por grupo.

Al cargar datos anteriores, cada sesión sin grupo se presenta por separado. Validar proyecto y máquina antes de enlazar miembros. Ignorar referencias ausentes, impedir duplicados y conservar la posibilidad de abrir el historial individual. Cerrar una pestaña libera espacio en la interfaz. Finalizar un agente pide confirmación y sólo detiene su proceso. El límite de ocho pestañas abiertas se gestiona aparte. Un borrador se conserva durante la navegación en la ventana, sin persistir su texto en el grupo.

## D2. Identidad y opciones

En el proceso hijo de Codex se omite `CODEX_INTERNAL_ORIGINATOR_OVERRIDE`. Se mantiene la validación de la versión del proveedor y del hilo. Para Claude, comprobar por separado resolución del ejecutable, inicio ACP, disponibilidad de la cuenta en el CLI oficial, argumentos de lanzamiento y primer turno, con y sin Forge. El diagnóstico explica la etapa y una acción útil. Sólo el detalle muestra la respuesta técnica sin secretos.

| Elección | Antes de iniciar | Entre turnos |
| --- | --- | --- |
| Codex | Pasar modelo y esfuerzo explícitos por las vías documentadas. | Consultar el catálogo disponible y las opciones ACP. Validar el par modelo y esfuerzo con el proveedor. |
| Claude Code | Usar las opciones admitidas por la versión comprobada del CLI. | Si falta control en vivo, ofrecer otro participante con ajustes editables. |
| Otro proveedor | Usar lo declarado por su entrada o por ACP. | Mostrar únicamente opciones anunciadas y aplicables. |
| Perfil, cuenta o instalación Forge | Resolver el agente, la cuenta y la instalación exacta compatible. | Crear una variante con instrucciones explícitas. El hilo original sigue accesible. |

El escritorio usa `session/set-config-option` y el adaptador usa `session/set_config_option`. Deshabilitar el envío durante un cambio pendiente. La confirmación establece el valor efectivo. Advertir del posible efecto en caché y costo antes de cambiar de modelo. La falta de catálogo conserva el valor efectivo y el uso normal del hilo.

## D3. Inicio, reanudación y seguridad

Correlacionar el inicio con la respuesta de `session/start`. En una reanudación, `session_started.payload.resumedFrom` identifica el origen y el resultado de `session/direct` sirve de respaldo. Unificar ambos caminos sin duplicar miembros ni robar el foco. Validar la cuenta, el agente y el comando exacto antes de pasar el entorno. Mantener las opciones de lanzamiento registradas aunque haya cambiado el perfil. El estado interno depende de `session/load`.

Los participantes pueden editar la misma carpeta. Conservar los bloqueos de edición y comunicar el alcance de las acciones. Cada permiso se resuelve por el mismo identificador desde el compositor o la bandeja. El registro enlaza a la decisión y conserva su resultado. Evitar dos solicitudes al resolver simultáneamente.

## D4. Compatibilidad y reversión

La agrupación es una función del escritorio. El evento adicional se documenta y se comprueba con todos los clientes. No cambia el transporte local ni la autenticación de los CLI. Una versión anterior puede presentar historiales independientes. Antes de retroceder, respaldar el estado local y conservar registros y perfiles. Verificar que el cliente nuevo lee registros sin procedencia.

Coordinar con `perfiles-forge-por-sesion`, `selector-de-modelo-que-sabe` y `codex-reanudar-y-mcp`. La primera entrega conserva la selección explícita de contexto y no depende de que esas propuestas se archiven. Queda abierta la causa del incidente de Claude. El criterio de cierre requiere evidencia específica.

## Lo que `conversacion-que-continua` toma de este cambio

Nota del 24 de diciembre de 2026. `conversacion-que-continua` (D10) cambia dos cosas de este diseño,
sin tocar sus decisiones:

- Un participante es una conversación. Un tramo retomado no suma un participante ni abre otra
  pestaña: el escritorio deja de seguir el `session_started` con `resumedFrom` para abrir el tramo
  nuevo (D3 de este cambio) y lo lee en el mismo hilo, con un separador. Los grupos guardados con el
  id de un tramo anterior se leen como su conversación, sin reescribir el estado guardado.
- El texto «Este agente terminó» (`conv.closed`) desaparece: el compositor de una conversación en
  pausa dice qué hará escribir. «Finalizar agente» pasa a «Pausar».
