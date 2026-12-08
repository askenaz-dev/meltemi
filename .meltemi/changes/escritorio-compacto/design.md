# Diseño del escritorio compacto

## D1. Una barra de comandos para toda la ventana

Los menús usan las acciones del escritorio y del editor. La barra permanece disponible entre vistas y cede el control a cualquier diálogo modal. El menú recuerda el campo de origen, comprueba que siga visible y devuelve el foco al ejecutar o cancelar. En CodeMirror se usan sus propias operaciones de historial. En los campos de texto se conserva el historial del control. Se deshabilitan acciones sin destino. Si el sistema deniega acceso al portapapeles, se indica el atajo disponible.

| Menú | Acciones |
| --- | --- |
| Archivo | Nueva sesión, abrir carpeta, abrir archivo del proyecto, guardar, guardar todo y ajustes. |
| Edición | Deshacer, rehacer, cortar, copiar, pegar y seleccionar todo. |
| Ver | Paleta, sesiones, proyecto, permisos, flota, consumo y editor. |
| Sesión | Crear sesión, propuesta o exploración con el modo indicado. |
| Ayuda | Guía, atajos, actualizaciones e información. |

Los accesos rápidos priorizan nueva sesión, carpeta, guardar, deshacer y rehacer. Los comandos de apertura y guardado reutilizan el diálogo de cambios pendientes. Guardar todo se detiene ante el primer rechazo y muestra el archivo afectado.

## D2. Jerarquía y navegación

El inicio conserva proyecto, agente y perfil compatible a la vista. Opciones despliega una fila bajo el texto. La alternativa de un inspector lateral permanente resta ancho a la conversación en el mínimo de 900 × 600. No se fija un inspector en esta entrega. La flecha de envío ocupa 34 × 34 píxeles, tiene nombre accesible, ayuda y foco visible. Encolar e interrumpir permanecen diferenciados durante la ejecución. La acción destructiva pide confirmación.

Los paneles abiertos conservan su estado al cambiar de vista. Sólo el activo recibe el foco. La cabecera separa el estado y el reloj de la fila de participantes. Los detalles técnicos se consultan bajo demanda. Conexión remota, permisos, errores y autorizaciones de edición mantienen prioridad. Se preservan etiquetas en español e inglés, contraste y movimiento reducido.

## D3. Actualizaciones y consentimiento

La acción superior y el menú Ayuda abren la misma pestaña de Ajustes. El cliente consulta el estado del host y reutiliza el flujo de descarga verificada. Una preferencia local separada permite preparar el instalador al salir. Ausente equivale a desactivada. Apagar la consulta automática también revoca esa opción. El ajuste global de configuración prevalece.

| Canal | Conducta |
| --- | --- |
| Windows MSI y macOS DMG independientes | Ofrecer preparación opcional al cerrar. El sistema gestiona la instalación final. |
| Forge | Identificar el paquete y explicar que se actualiza en conjunto. |
| Linux, gestores de paquetes, fuente o canal desconocido | Mostrar la vía específica disponible. Excluir preparación automática. |

Releer el canal y la versión en el host. Bloquear intentos duplicados y comprobar que la conexión sea local y las sesiones estén inactivas. Omitir la preparación si hay dudas, cambios pendientes o borradores. Revalidar antes de entregar el instalador al sistema. Un fallo de verificación impide abrirlo y deja una salida recuperable. El daemon y la webview siguen sin hacer consultas de actualización por su cuenta.

## D4. Compatibilidad y reversión

Coordinar con `ajustes-por-pestanas` para conservar la accesibilidad de la nueva pestaña y con `actualizacion-de-la-familia` para respetar cada canal. Revisar el comportamiento conjunto con `sesion-con-agentes`, en especial el estado entre turnos. Una versión anterior ignora la preferencia nueva. Antes de retroceder, desactivarla y conservar los datos del usuario. La reversión de interfaz no altera proyectos, sesiones, perfiles ni el paquete Forge.

## Revisión visual y accesos

La superficie de trabajo usa planos de grafito, texto de alto contraste y azul Egeo para la selección. La navegación agrupa destinos y proyectos. El panel de preferencias centra una columna de categorías y una de contenido, con miniaturas que representan el escritorio real. Las filas secundarias separan descripción y acción, con controles de lectura persistentes. La navegación con flechas mueve el foco y la selección juntos. La selección se indica de inmediato por forma y color, sin mover los controles. En ventanas estrechas se elige la categoría mediante un selector nativo.

La cuenta web pertenece al navegador. La autenticación de agentes pertenece al CLI de cada proveedor. La identidad de equipos permanece en Conexiones. No se deduce autenticación a partir del estado de instalación. Los nuevos ajustes de lectura tienen valores predeterminados compatibles con archivos anteriores.
