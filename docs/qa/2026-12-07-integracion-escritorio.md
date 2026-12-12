# Verificación de las sesiones y el escritorio

7 de diciembre de 2026 · [Plan conjunto](../plan-escritorio-multiagente.md) · [PR en borrador y comprobaciones de cada revisión](https://github.com/askenaz-dev/meltemi/pull/21/checks)

## Proveedores reales

Se usaron directorios desechables y mensajes de conectividad sin instrucciones de proyecto. Las pruebas directas rechazaban las peticiones de herramientas. No se guardaron credenciales en el informe.

- **A1**. Con la identidad heredada de Codex Desktop 0.156.1, el adaptador anterior devolvió `provider_version_unreadable` en `session/new`. El candidato abrió la sesión tanto con la variable heredada como sin ella. Se conserva la verificación del proveedor y de la versión del hilo.
- **A2**. Claude Code 2.1.336 contestó dos turnos por ACP. En el proyecto de ejemplo, el CLI de Meltemi completó una sesión de Claude con Forge editorial 1.0.0 y esfuerzo bajo. No se reprodujo el fallo de Claude que motivó el informe. El CLI también aceptó una petición con un nivel de prueba desconocido. Una respuesta correcta por sí sola no demuestra qué esfuerzo utilizó. La suite de adaptadores cubre binario ausente, autenticación, cierre prematuro y cancelación. Los mensajes de la interfaz distinguen esas causas.
- **A3 y A4**. La cuenta de Codex rechazó el modelo predeterminado en el primer turno aunque el saludo fuera válido. Tras seleccionar por ACP un modelo ofrecido por el CLI se confirmó el esfuerzo y se completaron dos turnos. Meltemi conserva la elección del usuario y no sustituye silenciosamente el modelo. Cuando la cuenta rechaza una opción, usar **Cambiar perfil** para iniciar otra conversación con esa cuenta y un modelo compatible. Las pruebas unitarias cubren catálogo tardío, modelo externo, rechazo de esfuerzo y cambio de modelo.

## Sesiones y escritorio

| Cobertura | Ejercicio y resultado |
| --- | --- |
| A5 y A6 | El daemon carga registros históricos. La prueba `resume_keeps_launch_choices_without_a_forge_binding` comprueba dos reanudaciones, un cambio del valor por defecto y el rechazo del comando modificado. El evento apunta al predecesor inmediato. |
| A7 y A8 | El navegador prueba selección exacta de instalación, creación concurrente ajena, un segundo agente, grupos con todos sus procesos terminados, cambio de equipo, reconexión e historial incompleto. El índice sobrevive a serialización con 13 miembros. Los ocho espacios disponibles para pestañas se gestionan aparte. |
| A9 y A10 | El reloj pasó de 9:59 a 10:00 sin desplazar el estado en ninguno de los dos ejes. Se abrió Codex desde Flota sin arrastrar el perfil editorial. Entrar sobre Revisión pendiente abrió el diseño del cambio correcto. |
| Permisos y navegación | El mismo permiso se decidió una vez por recorrido, con ratón y con Entrar en recorridos distintos. La lista de acciones se retiró al resolverse. Se comprobó que la actividad, el permiso y el envío caben en ventanas estrechas. |
| E1 a E3 | F10, flechas, Escape, selección, deshacer y rehacer en texto y CodeMirror. Ctrl+P encontró ambos archivos, incluido `otro.txt`. Guardar todo se detuvo al recibir `turn_in_flight` en el segundo archivo, sin enviar confirmación. El menú quedó bloqueado por el diálogo. Cancelar la navegación conservó la edición. |
| E4 y E5 | Con y sin carpeta, controles plegados, selección de modelo y esfuerzo, cambio de participante y conservación de borradores al volver de Editor y Actualizaciones. Se revisaron ES y EN, tema claro y oscuro, movimiento reducido y ventanas de 900 × 600, 1024 × 720 y 1280 × 840 en Chromium con IPC simulado. |
| E6 y E7 | Las pruebas diferencian consulta, descarga e instalación. Se simularon dos cierres seguidos, falta de consentimiento, actividad, permisos, borrador, equipo remoto, Forge y bloqueo de configuración. Si llega una sesión después de la descarga, el host recibe una orden de descarte. |
| E8 | En carpetas temporales se verificaron archivos simulados para MSI y DMG, alteración de bytes después de verificar, recuperación y versión ya instalada. No se ejecutó ningún instalador ni se modificó la copia del usuario. |

## Repetición y límites

En `desktop/ui` ejecutar `npm run check`, `npm run lint:i18n`, `npm run check:forms`, `npm test`, `npm run test:forge-ui` con `CHROME_BIN` y `npm run build`. En la raíz ejecutar `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --workspace` y `cargo test --workspace`. Construir el espacio completo asegura que las pruebas de conformidad encuentren los agentes de prueba. Las pruebas de la interfaz y los instaladores usan dobles. Los turnos de proveedores reales quedan fuera de CI.

La matriz de GitHub se consulta por el SHA del PR. La primera ejecución detectó que el inventario de guías debía clasificar el plan interno y que varias comprobaciones de escritorio exigían el diseño anterior. Se actualizaron para comprobar los comportamientos del plan. La verificación local de las especificaciones usa el motor de Meltemi y OpenSpec estricto sobre una copia temporal con los encabezados históricos normalizados.

**Reversión**. El paquete de prueba usa una carpeta de datos y un canal locales independientes. Cerrar esa ventana y volver al lanzador anterior conserva el perfil de origen. En la aplicación independiente se puede desactivar la preparación al salir en Actualizaciones. El registro añade un campo opcional y los grupos sólo contienen índices locales. No se migran credenciales, no se cambia el paquete de Forge y no se publica una versión.

Los ensayos con MSI y DMG no cubren la confirmación interactiva del sistema operativo ni una instalación real. La revisión visual en Chromium no certifica todas las combinaciones de escala nativa o lectores de pantalla. La revisión del propietario precede a la integración y al archivo.

## E9 · Revisión de Ajustes y de las vistas de trabajo

Se recorrieron Ajustes, Cuenta Meltemi, Nueva sesión, Flota, Sesiones, Permisos, Consumo, Proyecto y Editor en Chromium con datos de prueba. Con 1280 × 840 y 1536 × 816 se usó la navegación lateral. A 900 × 600, con el texto al 120 %, se recorrieron las siete categorías con el selector nativo y se comprobó el ancho de los paneles. La prueba conservó un borrador de Herramientas al cambiar idioma, tema, tamaño de texto y densidad.

El recorrido de componentes comprueba el foco y las tres acciones explícitas de cuenta. La prueba nativa rechaza destinos externos y comprueba los valores de idioma. Se consultaron las páginas públicas sin credenciales. El acceso mostró el selector de proveedor, la cuenta redirigió al login y el cierre presentó la confirmación. En la copia nativa de Windows, **Cuenta Meltemi → Iniciar sesión** abrió el selector oficial en Chrome. No se completó OAuth ni se cerró una sesión. El IDE no recibe la cookie del navegador ni afirma conocer al usuario autenticado. La prueba de preferencias comprueba la lectura de archivos antiguos y la persistencia del tamaño del texto y la densidad.
