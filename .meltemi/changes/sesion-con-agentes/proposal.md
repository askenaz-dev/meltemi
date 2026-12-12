# Sesión con agentes

**Implementación autorizada, en verificación** · [Plan conjunto](../../../docs/plan-escritorio-multiagente.md) · [Evidencia local](../../../docs/qa/2026-12-07-sesion-con-agentes.md)

## Motivación

El usuario quiere conservar el trabajo aunque termine el proceso que lo atiende, identificarlo por título y añadir participantes de distintos proveedores. Codex rechazó el saludo heredado de Codex Desktop. Hay también un fallo de Claude reportado que se investigará independientemente. El identificador abreviado y el estado que se desplaza dificultan seguir la conversación.

## Resultado y alcance

El trabajo local reúne conversaciones independientes de un mismo proyecto. Cada una conserva sus permisos, registro y configuración. El usuario elige un modelo y un esfuerzo compatibles, puede ajustar las opciones admitidas entre turnos y abre otra conversación para cambiar de cuenta o perfil vinculado.

Se modifican las capacidades existentes `own-adapters` para el inicio y las opciones, `acp-session` para la continuidad y `gui-shell` para los participantes, la lectura y la decisión de permisos. El contrato de eventos admite un dato opcional de procedencia. Los registros anteriores conservan su validez. La agrupación se guarda localmente. Se mantienen la autenticación de cada CLI y el transporte local.

Quedan fuera el intercambio automático de mensajes, la migración de conversaciones entre proveedores y la promesa de reanudar un hilo que el proveedor no puede cargar. Se coordina con [Escritorio compacto](../escritorio-compacto/proposal.md).
