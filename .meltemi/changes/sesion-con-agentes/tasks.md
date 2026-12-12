# Implementación de sesiones con agentes

[Verificación de integración](../../../docs/qa/2026-12-07-integracion-escritorio.md) · [Plan conjunto](../../../docs/plan-escritorio-multiagente.md) · [Evidencia del prototipo](../../../docs/qa/2026-12-07-sesion-con-agentes.md)

## 1. Prototipo local de conexión

- [x] 1.1 Aislar el arranque de Codex, comprobar la apertura de Claude y pasar el esfuerzo inicial.
- [x] 1.2 Probar el anuncio y el cambio de opciones de Codex entre turnos.

## 2. Prototipo local de interfaz

- [x] 2.1 Probar el inicio, la cabecera estable y la lectura de errores.
- [x] 2.2 Agrupar participantes en el escritorio y abrir variantes de perfil.

## 3. Evidencia inicial

- [x] 3.1 Ejecutar pruebas con dobles, apertura de los CLI instalados, navegador y copia separada de Windows.

## 4. Conexión y contrato definitivos

- [x] 4.1 Reproducir el saludo de Codex Desktop 0.156.1 con y sin la variable heredada. Verificar aislamiento del hijo, versión desconocida y discrepancia de hilo en meltemi-adapters. Cubrir A1.
- [x] 4.2 Aislar el incidente de Claude por etapas con y sin Forge. Probar ejecutable ausente, autenticación pendiente, opción incompatible, desconexión, cancelación y limpieza. Registrar versión y diagnóstico sin datos sensibles. Cubrir A2.
- [x] 4.3 Validar modelo y esfuerzo iniciales y por turno contra capacidades reales. Probar catálogo lento, modelo externo, cambio incompatible y rechazo sin alterar el valor confirmado. Cubrir A3 y A4.
- [x] 4.4 Verificar el esquema opcional de resumedFrom, lectura histórica, cuenta original, argumentos, doble reanudación y correlación de solicitudes concurrentes en daemon, CLI y escritorio. Cubrir A5 y A6.

## 5. Continuidad y lectura

- [x] 5.1 Probar persistencia del grupo con varios perfiles, reinicio, todos los agentes terminados, historial incompleto y proyectos distintos. Separar el límite de pestañas del número de participantes. Cubrir A7.
- [x] 5.2 Probar cambios de perfil y proveedor, selección exacta de Forge, variación de cuenta y edición simultánea. Verificar que no se copian credenciales, adjuntos ni permisos. Cubrir A8.
- [x] 5.3 Revisar títulos, errores, Flota, bandeja y reloj en ES/EN. Medir el indicador al cambiar duración y al llegar tarde el perfil. Cubrir A9 y A10.
- [x] 5.4 Verificar permiso único por teclado y ratón, decisión externa, vencimiento, rechazo y cierre de sesión. Conservar foco y posición de lectura. Cubrir el requisito modificado de permisos.

## 6. Cierre y revisión

- [x] 6.1 Registrar un recorrido autorizado de dos turnos por CLI en un proyecto desechable y documentar el resultado real de Claude. Mantener los dobles en CI. Identificar cualquier limitación sin declarar resuelto un fallo no reproducido.
- [ ] 6.2 Ejecutar conformidad, pruebas de adaptadores y daemon, lint, formato y compilación en Windows, Linux y macOS. Asociar evidencia a los escenarios, validar el cambio y solicitar revisión antes de archivar.
