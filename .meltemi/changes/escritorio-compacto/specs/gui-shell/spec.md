## ADDED Requirements

### Requirement: E1 Menús y accesos del escritorio

La franja superior SHALL ofrecer Archivo, Edición, Ver, Sesión y Ayuda con acciones reales y etiquetas en español e inglés.

#### Scenario: Accesos de uso frecuente

- **WHEN** se abre una vista de escritorio
- **THEN** la barra SHALL ofrecer nueva sesión, abrir carpeta, guardar, deshacer y rehacer, deshabilitando acciones sin destino.

#### Scenario: Recorrer con teclado

- **WHEN** se pulsa F10 y se navega con flechas, Inicio, Fin, Enter y Escape
- **THEN** el menú SHALL seleccionar acciones disponibles, ejecutar sólo la elegida y devolver el foco al cerrar.
- **AND** un diálogo modal SHALL conservar la prioridad del teclado.

#### Scenario: Nuevas tareas

- **WHEN** se elige una propuesta o una exploración desde Sesión
- **THEN** el compositor SHALL abrir el modo solicitado sin enviar texto ni borrar el borrador.

### Requirement: E4 Inicio y conversación compactos

El compositor SHALL priorizar el mensaje, el contexto y la acción principal. Las opciones adicionales SHALL estar disponibles bajo demanda.

#### Scenario: Proyecto ausente

- **WHEN** no se ha elegido carpeta
- **THEN** el inicio SHALL ofrecer Abrir carpeta y devolver el foco al borrador tras elegirla.

#### Scenario: Controles plegados

- **WHEN** hay un proyecto y un agente disponibles
- **THEN** el inicio SHALL mostrar proyecto, agente, perfil aplicable y Opciones, sin repetir el proyecto ni el modo por defecto.
- **AND** abrir y cerrar Opciones SHALL conservar modelo, esfuerzo, modo, autonomía y borrador, con el alcance de permisos legible.

#### Scenario: Envío normal

- **WHEN** la sesión está lista para una instrucción
- **THEN** la flecha de envío SHALL medir 34 por 34 píxeles, mostrar foco y exponer nombre y atajo accesibles.
- **AND** sin texto válido SHALL quedar deshabilitada; Enter SHALL enviar y Mayús+Enter insertar una línea (enmendado el 2026-12-18 por `pulido-de-la-sesion`).

#### Scenario: Turno activo

- **WHEN** el agente está trabajando y el usuario escribe otra instrucción
- **THEN** el compositor SHALL diferenciar Encolar de Interrumpir y enviar con los atajos existentes.

### Requirement: E5 Borradores al cambiar de vista

Las pestañas abiertas SHALL conservar sus borradores en memoria durante la navegación dentro de la ventana.

#### Scenario: Ida y vuelta por el editor

- **WHEN** se escribe en un chat, se abre un archivo, se consulta Actualizaciones y se vuelve al chat
- **THEN** el texto y la selección de opciones SHALL conservarse y ningún panel oculto tomará el foco.

### Requirement: E6 Acceso a la actualización del escritorio

Ayuda SHALL llevar a la pestaña Actualizaciones en Ajustes. La franja superior NO SHALL llevar un control permanente de actualización (enmendado el 2026-12-18 por `aviso-de-version-en-calma`).

#### Scenario: Consulta diaria y manual

- **WHEN** se abre la pestaña después de la consulta automática del día
- **THEN** la vista SHALL indicar la última consulta, las versiones, el canal y un control para consultar ahora sin repetir la consulta por visitar la pestaña.

#### Scenario: Configuración global y desconexión

- **WHEN** la configuración global impide consultas automáticas o la red falla
- **THEN** la interfaz SHALL explicar la causa, mantener disponible la consulta manual y permitir seguir trabajando.

#### Scenario: Distribución integrada

- **WHEN** se reconoce el lanzador de Forge
- **THEN** la pestaña SHALL explicar que el paquete completo gestiona la actualización sin ofrecer sustituir el IDE por separado.

### Requirement: E9 Preferencias legibles y accesos separados

El escritorio SHALL separar preferencias, cuentas y conexiones con navegación por teclado y una composición adaptable.

#### Scenario: Personalizar el entorno

- **WHEN** el usuario elige un tema, idioma, tamaño de texto o densidad
- **THEN** la aplicación SHALL aplicar la selección, reflejarla visualmente y conservarla entre aperturas.
- **AND** cambiar de categoría SHALL preservar los borradores y el foco accesible.

#### Scenario: Acceder a una cuenta

- **WHEN** el usuario abre el acceso a cuentas desde el lateral
- **THEN** el escritorio SHALL distinguir el acceso web de los perfiles de agente y de la conexión a otros equipos.
- **AND** SHALL mantener las credenciales en su proveedor y evitar presentar un acceso iniciado sin confirmación.

#### Scenario: Navegación coherente

- **WHEN** el proyecto activo aún no figura en el registro
- **THEN** el lateral SHALL evitar un mensaje contradictorio y mantener accesibles proyecto y sesiones.

## MODIFIED Requirements

### Requirement: Arquitectura visual de aplicación de escritorio

El escritorio SHALL conservar navegación lateral con proyecto, vistas, contadores y ajustes, zona superior con menús, contexto y paleta, y pie con conexión y actividad relevante. Los atajos de navegación SHALL mantenerse.

#### Scenario: Tres zonas presentes

- **WHEN** se abre cualquier vista
- **THEN** la navegación, la zona superior y el pie SHALL permanecer disponibles con una sola acción principal por contexto.

#### Scenario: Contadores vivos en el sidebar

- **WHEN** hay sesiones activas o permisos pendientes
- **THEN** Sesiones y Permisos SHALL actualizar sus contadores.

#### Scenario: La barra de estado dice la verdad de conexión

- **WHEN** el servicio local está conectado
- **THEN** el pie SHALL mostrar Conectado sin la ruta del socket, la tubería local ni la versión del daemon.
- **AND** los datos técnicos SHALL estar disponibles bajo demanda y los fallos se mostrarán con causa y remedio.

#### Scenario: Conexión remota

- **WHEN** el cliente opera sobre otra máquina
- **THEN** el pie SHALL identificar el destino remoto de forma visible.

### Requirement: La barra de estado dice sobre qué se trabaja

El pie SHALL identificar el proyecto y facilitar el acceso a sus decisiones, diferenciando actividad, espera de instrucciones y permisos pendientes.

#### Scenario: La barra nombra el proyecto y la compuerta que espera

- **WHEN** una revisión del proyecto espera una decisión
- **THEN** el pie SHALL indicar Revisión pendiente y permitir consultar el cambio y su artefacto con ratón y teclado.

#### Scenario: Sin compuerta pendiente, la barra dice cuántas changes hay

- **WHEN** hay cambios activos sin revisión pendiente
- **THEN** el pie SHALL indicar el número de cambios activos y omitir recuentos vacíos.

#### Scenario: Las sesiones que trabajan se distinguen de las que esperan

- **WHEN** hay agentes trabajando, listos o pendientes de autorización
- **THEN** el pie SHALL diferenciar los estados y evitar duplicar la misma señal de permiso.

### Requirement: Los segmentos llevan a su vista y ceden en orden declarado

Cada segmento accionable SHALL ofrecer nombre accesible y acceso mediante teclado. La conexión y las decisiones pendientes SHALL conservar prioridad.

#### Scenario: Un segmento lleva a su vista

- **WHEN** se activa proyecto, revisión, sesiones, permisos o consumo
- **THEN** la aplicación SHALL abrir la vista asociada.

#### Scenario: Al estrecharse, lo último que se cae

- **WHEN** el ancho disponible resulta insuficiente
- **THEN** el pie SHALL reducir primero el consumo, después el texto secundario y finalmente el nombre del proyecto.
- **AND** la conexión, el destino remoto y las decisiones pendientes SHALL mantenerse identificables.

### Requirement: Detener está al alcance de donde se escribe

El compositor SHALL distinguir la detención del turno y el fin del agente. Toda finalización de proceso SHALL exigir confirmación explícita.

#### Scenario: Detener desde el compositor

- **WHEN** el agente trabaja o espera una decisión
- **THEN** el compositor SHALL mostrar la acción de cancelar sin exigir desplegar opciones.

#### Scenario: Un verbo, dos accesos

- **WHEN** se solicita cancelar durante el trabajo o finalizar desde Opciones en reposo
- **THEN** ambos accesos SHALL usar la misma operación de cierre para el participante elegido y pedir la misma confirmación explícita.

#### Scenario: Agente en reposo

- **WHEN** el agente está listo para recibir más texto
- **THEN** Opciones SHALL ofrecer Finalizar agente, con confirmación y conservación del trabajo y del resto de participantes.

#### Scenario: Cancelación de la confirmación

- **WHEN** el usuario vuelve atrás en el diálogo
- **THEN** la aplicación SHALL conservar el proceso sin enviar una orden de cierre.

### Requirement: La pantalla de sesión conserva sus medidas

La cabecera SHALL separar la fila de identidad y estado de la fila de participantes. El reloj y los datos de perfil SHALL ocupar espacios independientes. El compositor SHALL reservar su espacio inicial.

#### Scenario: La cabecera cabe en una fila

- **WHEN** el escritorio mide 900 por 600 píxeles
- **THEN** la identidad y el estado SHALL caber en una fila, con participantes en otra y cancelación accesible en el compositor.

#### Scenario: El compositor nace con su alto

- **WHEN** se abre una sesión cuya ficha llega tarde
- **THEN** el transcript SHALL conservar el espacio reservado para el compositor.

#### Scenario: El documento no se desplaza

- **WHEN** se enfoca una opción o llega una solicitud de permiso
- **THEN** la superficie SHALL evitar desplazamiento horizontal del documento, solapamientos y saltos de lectura.

#### Scenario: El arranque no pasa por otra vista

- **WHEN** se está recuperando la última vista
- **THEN** el escritorio SHALL esperar a conocerla sin mostrar Ajustes transitoriamente.
