<!-- SPDX-License-Identifier: Apache-2.0 -->
# Barrido de Meltemi IDE — 5 de diciembre de 2026

Base auditada `7c0896b` de `main`. Recorrido de la interfaz de escritorio en Chromium sobre Windows, usando los componentes de producción y respuestas simuladas por la capa IPC de Tauri. Se recorrieron Nueva sesión con y sin proyecto, el selector de Forge, una sesión con permiso pendiente, la bandeja, Flota, Proyecto y Ajustes. Las capturas incluyen español, inglés, tema oscuro y tema claro. La comprobación no ejercitó agentes reales, macOS, Linux ni Android. Las prioridades son hipótesis de diseño que deben probarse con el flujo de trabajo real.

## Posicionamiento

**ES — Meltemi IDE, el orquestador local de tus agentes de código.** Usa Claude Code y Codex desde el mismo lugar. Lanza y retoma sesiones, decide permisos y revisa lo que cambió.

**EN — Meltemi IDE, the local orchestrator for your coding agents.** Use Claude Code and Codex from one place. Start and resume sessions, decide what they can do, and review what changed.

«Meta-harness» describe la capa que Meltemi pone por encima de los harnesses. La categoría pública se entiende mejor con «orquestador local» y acciones concretas. El término también identifica una investigación de optimización automática de harnesses. Conviene usarlo explicado en arquitectura y en textos para audiencias técnicas. El sitio ya habla de plano de control y Warp usa *multi-harness orchestration* para su producto de nube. La propuesta propia de Meltemi une ejecución local, permisos y revisión con el trabajo por especificaciones. [Meltemi IDE](https://meltemi.dev/ide/) · [ACP](https://agentclientprotocol.com/get-started/introduction) · [Warp](https://www.warp.dev/blog/multi-harness-cloud-agent-orchestration) · [Meta-Harness, Lee et al.](https://arxiv.org/abs/2603.28052)

| Pieza | Qué aporta al flujo |
| --- | --- |
| Claude Code, Codex y otros harnesses compatibles | Ejecutan los turnos con sus herramientas, modelos y autenticación. Las capacidades dependen del adaptador. |
| Meltemi IDE | Orquesta sesiones por ACP y reúne permisos, registro, reanudación y revisión. Las tareas del método pueden usar worktrees y puntos de restauración. Una sesión libre puede operar sobre la carpeta del proyecto. |
| Meltemi Forge | Compone y versiona perfiles de reglas, skills y otros componentes. La primera integración de perfiles administrados por sesión en el IDE es con Claude Code. |
| Meltemi Diagrams | Aporta el contexto visual editable. El piloto con Forge usa un diagrama de entrada y guarda una revisión del resultado en el historial local. |

La demostración comercial puede empezar con un diagrama de onboarding, abrirlo como contexto en una sesión de Claude Code con el perfil editorial y mostrar la aprobación y revisión resultante. Después puede abrir una segunda sesión en Codex en el mismo proyecto y mostrar cómo se identifican y supervisan ambas. La segunda sesión demuestra el control de varios harnesses. La elección de agente y el traspaso del contexto los hace el usuario. [Integración de perfiles por sesión](../../.meltemi/changes/perfiles-forge-por-sesion/proposal.md) · [Reglas por agente](../harness.md)

## Hallazgos y primeros ajustes

| Prioridad | Evidencia | Acción |
| --- | --- | --- |
| Alta | A 900 px el aviso de espera del compositor invade el área del botón Cancelar. El mínimo de la ventana es 900 px. | Corregido en esta rama. La fila admite salto de línea y los mensajes largos conservan espacio. |
| Alta | Un permiso pendiente muestra Permitir y Denegar en el transcript y las repite en el compositor. La bandeja, además, presenta la sesión por ID. | Consolidar la decisión en el compositor, conservar la referencia junto a la herramienta y mantener la bandeja como vista entre sesiones. Requiere modificar requisitos vigentes. |
| Alta | El inicio sin proyecto pide abrir una carpeta con un aviso de texto. La acción existe en el menú del chip y en la barra lateral. Con proyecto, el nombre del harness y el perfil se cortan entre seis controles. | Dar a «Abrir carpeta…» el foco principal cuando falta contexto. Con proyecto, dejar a la vista carpeta, harness y perfil compatible. Agrupar modelo, modo y autonomía en opciones secundarias, con el alcance efectivo de permisos legible antes de enviar. |
| Alta | «Continuar» distinguía las sesiones por el ID del agente y por su estado. Dos tareas con el mismo agente y estado podían verse iguales. | Corregido en esta rama. Cada botón usa el título de la tarea, conserva el avatar y expone el agente, el ID y el proyecto en su texto emergente. |
| Media | En el selector de Forge el rótulo «Nombre del diagrama» se repartía alrededor del otro campo. | Corregido en esta rama. Los dos campos tienen rótulo propio y ocupan el ancho del panel. La selección de archivos y el uso conjunto con adjuntos quedan para el rediseño del compositor. |
| Media | Flota destaca «N2 · declarado», «detectado» y «configurado». El significado práctico se descubre en el detalle. | Mostrar primero qué se puede iniciar, qué falta y cómo resolverlo. La procedencia, los niveles y la verificación siguen disponibles en el detalle. |
| Media | En Proyecto, la aprobación pendiente y un tablero de cambios compiten por atención. Hay cuatro entradas a tareas del método y la barra de estado vuelve a anunciar la aprobación. | Dar prioridad al trabajo que espera revisión y llevar a la decisión concreta. Verificar el flujo con `herramientas-a-la-vista` y `anotar-el-diff` para que la propuesta reutilice el detalle previsto. |

## Propuesta para la siguiente iteración

1. **Una decisión por permiso.** Los botones viven en el compositor de la sesión. En la conversación, la herramienta muestra qué pidió y ofrece un enlace que enfoca la decisión. Al resolverla aparece el resultado y quién decidió. La bandeja conserva la cola entre proyectos y puede abrir la sesión por título. Mantener los rótulos enviados por el agente, el teclado y la opción de texto libre con su efecto explícito. Actualizar «La pregunta se contesta donde se escribe» y coordinar el delta de `conversacion-en-calma`.
2. **Una sesión con contexto visible.** Sin carpeta, la acción primaria abre el selector y devuelve el foco al borrador. Con carpeta, el compositor muestra qué harness y perfil va a usar. Cambiar de harness deja visible cuál será el perfil efectivo. Validar con una instalación Claude más Forge y con una sesión Codex sin perfil administrado, incluidos proyectos sin agentes detectados.
3. **Operación desde Sesiones y Flota.** Abrir trabajo pendiente por título y diferenciar «trabajando», «espera mi permiso» y «espera otra instrucción». Desde Flota, llegar al arranque o al remedio con un siguiente paso visible. Desde la sesión, acceder al resultado, al diff o a la revisión del diagrama con el contexto que el adaptador haya entregado.

La primera prueba de uso arranca en una instalación limpia y termina cuando la persona identifica el harness y el perfil activos, abre dos sesiones, encuentra el permiso pendiente y llega a la revisión. Repetir el recorrido con ratón y solo teclado, en ambos idiomas y con la barra expandida a 900 × 600. Conservar la posición de lectura del transcript y comprobar que cada decisión envía una sola llamada.

## Verificación de esta rama

- Chromium sobre Windows. Doce capturas antes y después. Con permiso pendiente, el texto y los controles del compositor quedaron separados a 900, 1024 y 1280 px. También se comprobó la selección por título en recientes y la edición de los campos de Forge.
- `svelte-check`, lint de traducciones, 149 pruebas de componentes y funciones, build de escritorio y móvil, y smoke de Forge en Chrome.
