# mobile-companion — delta

## ADDED Requirements

### Requirement: El compañero conserva lo que muestra mientras el canal vive

Mientras el canal siga siendo el mismo, el compañero NO SHALL vaciar ni volver a
leer la lista de sesiones, la sesión abierta ni los permisos por recibir otra vez el
estado de la conexión. Lo que cambia en el equipo SHALL llegar por las
notificaciones del daemon. Recuperar el canal SHALL reconciliar como hasta ahora.

#### Scenario: La sesión abierta no parpadea en el teléfono

- **WHILE** el canal vive y hay una sesión abierta con un permiso que espera
- **THEN** su historial y el acceso al permiso SHALL permanecer a la vista
- **AND** el compañero NO SHALL volver a pedir la lista ni el registro

#### Scenario: Lo que cambia llega sin sondeo

- **WHEN** una sesión cambia de estado, otro cliente abre una sesión o un permiso se
  resuelve en otra superficie
- **THEN** el compañero SHALL mostrarlo sin que nadie actualice la pantalla

### Requirement: El permiso que espera se cuenta desde cualquier destino

La navegación del compañero SHALL decir cuántos permisos esperan a una persona, con
la cifra a la vista y la frase completa para un lector de pantalla. Un permiso vencido
NO SHALL contarse.

#### Scenario: Se ve sin entrar en Permisos

- **WHILE** un permiso espera y se está en otro destino
- **THEN** el destino Permisos SHALL mostrar la cifra
- **AND** su nombre accesible SHALL decir que espera

### Requirement: La actividad del compañero se lee sin protocolo

La actividad de una sesión en el compañero SHALL decir con palabras cómo terminó o
qué falló, y NO SHALL mostrar identificadores ni errores crudos que conoce. Un turno
que todavía no dijo ni hizo nada NO SHALL dibujar una tarjeta vacía.

#### Scenario: Pensar en silencio no dibuja una tarjeta

- **WHEN** el agente solo ha enviado pensamientos
- **THEN** la actividad NO SHALL mostrar un turno suyo

#### Scenario: El final y el fallo se dicen con palabras

- **WHEN** una sesión termina por inactividad o su agente no arranca
- **THEN** la actividad SHALL decirlo en el idioma de la aplicación

### Requirement: Solo lo que persiste lleva la marca de persistente

El compañero SHALL marcar como persistente la opción cuyo efecto sobrevive a la
sesión, sea para permitir o para rechazar, y NO SHALL marcar la que dura solo la
sesión.

#### Scenario: Solo lo que persiste lleva la marca

- **WHEN** una petición ofrece permitir durante la sesión y permitir siempre
- **THEN** solo la segunda SHALL llevar la marca
