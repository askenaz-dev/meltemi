# Escritorio compacto · 7 de diciembre de 2026

[Plan](../../.meltemi/changes/escritorio-compacto/tasks.md) para la segunda revisión de la interfaz en Windows. La compilación local de desarrollo se mantiene separada de las dos copias anteriores. Comparte los recursos de Diagrams mediante una unión de directorio con la copia de agentes.

## Recorrido verificado en navegador

- Se escribió un borrador, se deshizo desde **Edición** y se rehizo con el acceso directo. F10 abre los menús, las flechas cambian de menú y Escape devuelve el foco.
- Ctrl+P abrió un archivo de prueba en CodeMirror. Deshacer, rehacer y guardar enviaron el texto esperado al transporte simulado, respetando el control de ediciones concurrentes. El borrador sobrevivió al paso por Editor y Actualizaciones.
- El inicio y la conversación usan un botón de envío de 34 píxeles y conservan Ctrl+Enter. La prueba de Forge cambió el esfuerzo, plegó Opciones y comprobó el valor enviado.
- El pie oculta la ruta local. Se verificaron los anchos de 900, 1024 y 1280 píxeles y la posición estable del estado de espera.
- Se simuló la salida con un MSI disponible y la opción activada. No hubo solicitudes de instalación con la opción desactivada, sesiones activas, Forge ni bloqueo de configuración. No se descargó ni se instaló una versión real.

## Comprobaciones

Pasaron 149 pruebas de interfaz, 13 del escritorio en Rust, la prueba de Forge en navegador, la revisión de tipos e idiomas, formato y Clippy. El empaquetado de Vite advierte sobre el tamaño del JavaScript principal. Las capturas del recorrido con datos simulados están en `C:/meltemi/artifacts/ide-agentes/ux-menu`.

## Comprobación de la aplicación de Windows

Se abrió la copia local mediante su acceso directo. El botón superior llevó a la pestaña
Actualizaciones. La consulta automática estaba habilitada y mostraba una consulta reciente.
La aplicación identificó el canal de Forge y explicó cómo se distribuye. Desde Archivo se
volvió a Nueva sesión. Quedaron seleccionados Onboarding, Claude Code y editorial.
