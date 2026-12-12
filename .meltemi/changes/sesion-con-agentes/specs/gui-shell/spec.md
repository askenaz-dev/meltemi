## ADDED Requirements

### Requirement: A7 Trabajo con varios participantes

El escritorio SHALL conservar por proyecto y máquina grupos de conversaciones independientes del tiempo de vida de sus procesos.

#### Scenario: Volver sin procesos activos

- **WHEN** se terminan todos los agentes, se cierra el escritorio y se abre el trabajo de nuevo
- **THEN** el selector SHALL permitir leer los historiales y añadir otro participante sin exigir un proceso activo.

#### Scenario: Pestañas e historiales parciales

- **WHEN** se alcanza el límite de pestañas o falta un registro
- **THEN** el escritorio SHALL conservar los demás miembros y ofrecer una forma de volver a abrirlos.

#### Scenario: Inicio ajeno en paralelo

- **WHEN** se recibe el evento de otro inicio antes de la respuesta de la petición propia
- **THEN** el cliente SHALL enlazar únicamente al participante identificado por su respuesta o por la reanudación correlacionada.
- **AND** el evento y la respuesta del mismo sucesor SHALL producir una sola entrada.

### Requirement: A8 Cambio de perfil y ajustes del turno

El escritorio SHALL distinguir entre una opción que el proveedor puede cambiar en el hilo y una identidad que necesita otro participante.

#### Scenario: Cambio de cuenta o harness

- **WHEN** se elige otro perfil, cuenta, instalación o proveedor
- **THEN** el escritorio SHALL pedir instrucciones para una conversación nueva y conservar la anterior sin copiar mensajes, adjuntos, credenciales ni permisos.
- **AND** sólo SHALL ofrecer instalaciones Forge compatibles con el agente y proyecto elegidos.

#### Scenario: Configuración en vivo

- **WHEN** el agente está listo y anuncia opciones de modelo o esfuerzo
- **THEN** el escritorio SHALL permitir editar los valores admitidos, avisar del efecto en caché y costo y esperar confirmación antes de enviar.
- **AND** si se rechaza, SHALL restaurar el valor confirmado y mostrar la causa.

#### Scenario: Configuración sólo al inicio

- **WHEN** el agente no anuncia la opción solicitada
- **THEN** la interfaz SHALL indicar cómo abrir otro participante con esa opción y conservar el original.

### Requirement: A9 Identidad y lectura estables

Cada conversación SHALL mostrar un título legible y un estado estable en todas las vistas de uso habitual.

#### Scenario: Identificación por tarea

- **WHEN** el título falta o dos sesiones usan el mismo agente
- **THEN** la interfaz SHALL distinguirlas por tarea o por agente, proyecto y hora sin presentar un UUID como título.
- **AND** el identificador completo y el binario SHALL seguir disponibles en el detalle.

#### Scenario: Espera estable

- **WHEN** el cronómetro pasa de 9 minutos 59 segundos a 10 minutos o llega tarde el perfil
- **THEN** el indicador Listo SHALL conservar sus coordenadas con la ventana fija y sin animación de actividad.

#### Scenario: Fallo visible

- **WHEN** el agente devuelve un error ACP
- **THEN** la conversación SHALL mostrar causa y acción en el idioma elegido y mantener disponible el registro técnico.

### Requirement: A10 Orientación al iniciar y revisar

Flota y Proyecto SHALL poner la siguiente acción disponible por delante de los datos internos.

#### Scenario: Agente no disponible

- **WHEN** se abre Flota con un agente sin instalar o sin configurar
- **THEN** la vista SHALL indicar qué falta y facilitar el paso siguiente, con la procedencia técnica en el detalle.

#### Scenario: Revisión pendiente

- **WHEN** un proyecto tiene una decisión pendiente
- **THEN** la acción de revisión SHALL conducir al cambio y al artefacto correspondientes.

## MODIFIED Requirements

### Requirement: El permiso se lee con la herramienta que lo pidió

La conversación SHALL mostrar la petición junto a la herramienta y enlazar con una única lista de decisiones en el compositor. El contenido distinto al de la herramienta SHALL identificarse. La bandeja SHALL usar la misma solicitud.

#### Scenario: Un permiso decidido por una regla ocupa una línea

- **WHEN** una regla resuelve el permiso de una herramienta
- **THEN** la conversación SHALL indicar el resultado y quién decidió en una línea sin partir el turno.
- **AND** la regla aplicada SHALL poder consultarse en palabras.

#### Scenario: Un permiso pendiente ofrece sus opciones

- **WHEN** una petición espera una decisión
- **THEN** la conversación SHALL ofrecer un enlace que enfoca las opciones del compositor, accesibles con teclado y con sus rótulos originales.

#### Scenario: Resolución simultánea

- **WHEN** la bandeja resuelve o vence el permiso mientras el usuario consulta la conversación
- **THEN** el compositor SHALL retirar las acciones y reflejar el resultado sin emitir otra decisión.
