# Implementación del escritorio compacto

[Verificación de integración](../../../docs/qa/2026-12-07-integracion-escritorio.md) · [Plan conjunto](../../../docs/plan-escritorio-multiagente.md) · [Evidencia del prototipo](../../../docs/qa/2026-12-07-escritorio-compacto.md)

## 1. Prototipo local de escritorio

- [x] 1.1 Integrar la barra de menús y probar la edición contextual.
- [x] 1.2 Probar el inicio, el chat y el pie simplificados.

## 2. Prototipo local de actualización

- [x] 2.1 Exponer la consulta y simular la preparación al salir.

## 3. Evidencia inicial

- [x] 3.1 Ejecutar el recorrido de navegador y abrir la compilación de Windows en un entorno separado.

## 4. Interfaz definitiva

- [x] 4.1 Integrar Archivo, Edición, Ver, Sesión y Ayuda con los comandos existentes. Verificar accesos rápidos, F10, flechas, Escape, tabulación y bloqueo por diálogos modales. Cubrir E1.
- [x] 4.2 Verificar el destino del foco al cortar, copiar, pegar, seleccionar, deshacer, rehacer, abrir y guardar. Probar varios archivos, bloqueo de edición y cancelación de salida. Cubrir E2 y E3.
- [x] 4.3 Comprobar el inicio vacío, las opciones plegables, el alcance de autonomía, el envío compacto, la cola, la interrupción y el regreso al borrador tras abrir ajustes o archivos. Cubrir E4 y E5.
- [x] 4.4 Verificar cabecera, cancelación y pie con conexión local, remota y fallida. Conservar revisión pendiente, diagnóstico y acceso al estado sin identificadores técnicos en la vista habitual. Cubrir los cinco requisitos modificados de gui-shell.

## 5. Actualización definitiva

- [x] 5.1 Validar la pestaña Actualizaciones, la acción superior, la consulta diaria, la consulta manual sin red y la prioridad de configuración. Probar los canales de Forge, código fuente y gestores externos. Cubrir E6.
- [x] 5.2 Verificar consentimiento persistente y revocable, cierre repetido, borradores ocultos, archivos sucios, permisos, sesiones remotas, estado desconocido y carreras entre consulta y cierre. Cubrir E7 y el requisito modificado de consentimiento.
- [ ] 5.3 Ensayar en entornos desechables el instalador de Windows y la imagen de macOS, incluidos fallo de integridad, cancelación, recuperación y versión ya instalada. Confirmar que ninguna prueba cambia el paquete del usuario. Cubrir E8.

## 6. Aceptación y entrega

- [ ] 6.1 Recorrer el flujo con teclado y ratón en español e inglés, temas claro y oscuro, movimiento reducido y ventanas de 900 × 600, 1024 × 720 y 1280 × 840. Revisar foco, contraste, solapamientos y escala de Windows.
- [ ] 6.2 Integrar con el trabajo multiagente. Probar sesión, permiso único, revisión, editor y regreso a la conversación. Ejecutar comprobaciones de Svelte, i18n, navegador, Rust y compilaciones multiplataforma.
- [ ] 6.3 Actualizar guías bilingües, registrar evidencia por escenario, ensayar reversión y validar las dos propuestas juntas contra las especificaciones vigentes. Someter a revisión antes de integrar o archivar.

## 7. Revisión del entorno de trabajo

- [x] 7.1 Reestructurar Ajustes, las vistas previas y las preferencias de lectura persistentes.
- [x] 7.2 Unificar navegación, jerarquía, inicio, listas, controles y estados vacíos del escritorio.
- [x] 7.3 Separar el acceso a cuentas del uso local y de la conexión de equipos.
- [x] 7.4 Comprobar distribución, teclado, idiomas, persistencia, accesos y compilación de escritorio.
