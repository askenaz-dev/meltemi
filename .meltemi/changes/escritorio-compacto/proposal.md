# Escritorio compacto

**Implementación autorizada, en verificación** · [Plan conjunto](../../../docs/plan-escritorio-multiagente.md) · [Evidencia local](../../../docs/qa/2026-12-07-escritorio-compacto.md)

## Motivación

Las funciones del escritorio están dispersas. La ruta interna ocupa el pie, los controles compiten con el texto y la consulta de versiones queda escondida. Se necesita acceder a la edición y a las actualizaciones desde cualquier vista sin perder trabajo.

## Resultado y alcance

Se modifican tres capacidades existentes. `gui-shell` aporta menús, acciones rápidas, opciones plegables y estados legibles. `edit-surface` conecta los comandos con el documento y el borrador correctos. `update-channel` hace visible la consulta automática e introduce consentimiento revocable para preparar el instalador del escritorio al salir.

El cambio conserva los permisos, los atajos de envío y la confirmación del instalador del sistema. El prototipo aporta una primera versión para Windows. El plan incluye las pruebas de compatibilidad, concurrencia y accesibilidad que faltan. Se coordina con [Sesión con agentes](../sesion-con-agentes/proposal.md). Se excluyen la instalación silenciosa, la sustitución individual del IDE dentro de Forge y una reescritura del editor.

## Revisión del escritorio y de los accesos

El propietario pide revisar todo el entorno a partir de la captura de Ajustes. La revisión abarca la navegación, las superficies de trabajo, la legibilidad y el acceso a las cuentas. La aplicación local sigue disponible sin autenticarse.
