# Sesiones con varios agentes · 7 de diciembre de 2026

Verificación local en Windows sobre la rama `codex/ide-meta-harness-ux` con base `a52acc5`. El [plan](../../.meltemi/changes/sesion-con-agentes/tasks.md) y los escenarios describen el cambio. Esta compilación de desarrollo se prueba por separado de la distribución existente de Forge.

## Qué se puede probar

1. En el proyecto Onboarding, elige Claude Code y el perfil editorial. Revisa Modelo y Esfuerzo antes de escribir la primera instrucción.
2. En la conversación, pulsa **Añadir agente** y elige Codex. Escribe las instrucciones para ese participante. El selector permite volver al hilo de Claude. Los participantes comparten carpeta y pueden editar los mismos archivos. Cada uno mantiene su historial y sus permisos. No se transfieren mensajes entre ellos.
3. Cuando Codex indique **Listo**, elige las opciones anunciadas para el próximo turno. Un modelo activo que no figura en el catálogo puede carecer de selector de esfuerzo. **Cambiar perfil** crea un participante nuevo y conserva el anterior.
4. Pulsa **Finalizar agente**. Al volver desde Sesiones se puede leer la conversación y añadir otro agente aunque todos hayan terminado. Reanudar el mismo hilo depende del proveedor. La agrupación se guarda en el escritorio local. Los borradores se conservan al alternar pestañas abiertas.
5. Abre el menú de detalles para ver el identificador completo y el ejecutable. El registro técnico sigue disponible para diagnóstico.

## Evidencia

| Comprobación | Resultado |
| --- | --- |
| CLI oficiales en carpetas temporales | Inicialización y apertura ACP correctas con ambos. Se reprodujo el entorno con el originador de Codex Desktop. Codex confirmó cambios de modelo y esfuerzo por ACP. Se comprobó el argumento de esfuerzo de Claude Code 2.1.336. |
| Navegador con datos simulados | Selección de perfil, permisos, segundo agente, aislamiento de notificaciones, persistencia del grupo, regreso al borrador y confirmación de ajustes. Sin desplazamiento horizontal ni vertical del estado durante el cambio de duración. |
| Ventana nativa | Arranque con datos y daemon propios. Se verificaron la portada en español, el proyecto Onboarding, el perfil editorial, la detección de Claude Code, Codex CLI y OpenCode, y los controles de configuración. |
| Rust | 185 pruebas de adaptadores, 323 del daemon, 12 del escritorio, 46 de conformidad y 52 de integración en diez ejecutables. Formato y Clippy sin errores. |
| Interfaz | 149 pruebas, recorrido de Forge en navegador, tipos e idiomas correctos. Compilación satisfactoria con advertencia de Vite por tamaño del paquete principal. |

Los turnos y permisos se probaron con dobles. No se enviaron instrucciones a modelos reales ni se reprodujo un fallo de conexión de Claude en esta máquina. No se verificaron otras plataformas. La copia de Windows no está firmada ni publicada. Las capturas de navegador y los registros locales están en `C:/meltemi/artifacts/ide-agentes`.
