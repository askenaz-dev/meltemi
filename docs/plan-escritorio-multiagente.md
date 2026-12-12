# Meltemi · Escritorio y sesiones con varios agentes

**7 de diciembre de 2026 · Implementación aprobada y en verificación.** La rama de trabajo es `codex/ide-meta-harness-ux`, basada en `a52acc5`. El plan reúne 26 requisitos y 72 escenarios. Las tareas distinguen las pruebas del prototipo y las verificaciones de la implementación.

## Experiencia de principio a fin

1. Al abrir Meltemi, el usuario encuentra Archivo, Edición, Ver, Sesión y Ayuda. Puede abrir una carpeta o retomar un trabajo por su título. Si falta un agente, Flota explica cómo habilitarlo.
2. En Nueva sesión se ven el proyecto, el agente y el perfil aplicable. **Opciones** reúne modelo, esfuerzo, autonomía y modo. El alcance de los permisos sigue visible. Una flecha compacta envía la instrucción.
3. El encabezado conserva el título y un estado estable. Un fallo de conexión identifica el proveedor y ofrece un siguiente paso. La información técnica queda disponible en el detalle.
4. **Añadir agente** incorpora otra conversación al trabajo. Cada participante mantiene su propio contexto y permisos. Al finalizar el último proceso se conserva el trabajo. El usuario decide expresamente qué comparte al abrir otro perfil.
5. El usuario puede alternar entre chat, editor y ajustes sin perder el borrador. Una solicitud de permiso tiene una sola lista de acciones en la conversación. La bandeja continúa disponible.
6. **Cuenta Meltemi** abre el acceso web en el navegador. Las cuentas de agentes siguen en los CLI oficiales. **Ajustes → Apariencia** permite cambiar tema, idioma, tamaño del texto y densidad.
7. **Actualizaciones** distingue la consulta diaria, la actualización manual y la preparación opcional del instalador al salir. La copia de Forge identifica su canal de distribución.

## Orden de implementación

| Fase | Trabajo y dependencias | Evidencia para cerrar |
| --- | --- | --- |
| 1. Conexión y configuración | [Agentes, 4.1–4.4](../.meltemi/changes/sesion-con-agentes/tasks.md). Reproducir el fallo de Codex. Investigar Claude por separado. Estabilizar el contrato antes de conectar la interfaz. | Pruebas de protocolo, inicio, rechazos y carga de sesiones anteriores. |
| 2. Trabajo persistente | [Agentes, 5.1–5.4](../.meltemi/changes/sesion-con-agentes/tasks.md). Usar el contrato de la fase 1. | Reiniciar el escritorio con todos los agentes terminados, volver a abrir el grupo y añadir otro participante. |
| 3. Escritorio | [Escritorio, 4.1–4.4](../.meltemi/changes/escritorio-compacto/tasks.md). Menús y editor pueden avanzar junto a la fase 2. El chat compacto necesita sus estados y acciones. | Recorrido de teclado, guardado protegido, permisos, borradores y capturas comparables. |
| 4. Actualización | [Escritorio, 5.1–5.3](../.meltemi/changes/escritorio-compacto/tasks.md). Depende de que las sesiones vivas y el trabajo pendiente se puedan comprobar. | Matriz de canales, consentimiento, inactividad, firma de procedencia cuando corresponda y fallos sin instalación. |
| 5. Integración | [Agentes, 6.1–6.2](../.meltemi/changes/sesion-con-agentes/tasks.md) y [escritorio, 6.1–6.3](../.meltemi/changes/escritorio-compacto/tasks.md). | Matriz completa, evidencia por escenario y revisión del propietario antes de integrar. |

## Contratos

| Cambio | Decisiones y requisitos |
| --- | --- |
| [Sesión con agentes](../.meltemi/changes/sesion-con-agentes/proposal.md) | [Diseño](../.meltemi/changes/sesion-con-agentes/design.md) · [Adaptadores](../.meltemi/changes/sesion-con-agentes/specs/own-adapters/spec.md) · [Sesiones ACP](../.meltemi/changes/sesion-con-agentes/specs/acp-session/spec.md) · [Interfaz](../.meltemi/changes/sesion-con-agentes/specs/gui-shell/spec.md) |
| [Escritorio compacto](../.meltemi/changes/escritorio-compacto/proposal.md) | [Diseño](../.meltemi/changes/escritorio-compacto/design.md) · [Interfaz](../.meltemi/changes/escritorio-compacto/specs/gui-shell/spec.md) · [Edición](../.meltemi/changes/escritorio-compacto/specs/edit-surface/spec.md) · [Actualización](../.meltemi/changes/escritorio-compacto/specs/update-channel/spec.md) |

## Límites y decisiones para revisión

- Se mantiene el nombre Meltemi IDE. «Orquestador local de agentes» describe su función. Un cambio de marca queda fuera de estas entregas.
- La agrupación pertenece al escritorio. Los agentes comparten archivos del proyecto y pueden competir por una edición. Se mantienen los controles de concurrencia. Esta propuesta excluye la delegación automática y el intercambio implícito de contexto.
- Cambiar modelo o esfuerzo en el hilo exige confirmación del proveedor. Cambiar de cuenta, perfil vinculado o proveedor crea otro participante. La reanudación nativa de Codex y el catálogo entre sesiones tienen propuestas propias.
- Se permite preparar el instalador independiente al salir sólo por autorización expresa y revocable. La instalación final queda en manos del usuario. Actualizar Forge como paquete requiere su propio canal de distribución.
- Se priorizan los controles plegables sobre un panel lateral permanente para preservar la conversación a 900 × 600. Se evaluará el resultado con teclado y ratón antes de ampliar el diseño.

## Evidencia y aprobación

La [verificación de integración](qa/2026-12-07-integracion-escritorio.md) registra las pruebas de proveedores reales, persistencia, edición, permisos y entrega al instalador. Los informes siguientes corresponden al prototipo previo.

El [barrido inicial](qa/2026-12-05-barrido-ux.md), la [prueba de agentes](qa/2026-12-07-sesion-con-agentes.md) y la [prueba de escritorio](qa/2026-12-07-escritorio-compacto.md) describen resultados locales. Se comprobó la apertura ACP de ambos CLI. Los turnos completos y el instalador se simularon. El fallo de Claude sigue sin reproducción confirmada.

**Validación documental** · El motor de Meltemi validó ambos cambios contra las especificaciones vigentes. OpenSpec también los aceptó en modo estricto en una copia temporal con los encabezados de documento que su lector exige para `gui-shell`, `own-adapters` y `update-channel`. Las especificaciones canónicas permanecen intactas. La validación documental comprueba estructura y compatibilidad de los cambios propuestos. El cumplimiento de cada escenario se evaluará durante la implementación.

El propietario autorizó la implementación de las cinco fases y un PR en borrador. Revisar las evidencias y archivar por separado sólo tras la aceptación. La publicación queda fuera de este plan.
