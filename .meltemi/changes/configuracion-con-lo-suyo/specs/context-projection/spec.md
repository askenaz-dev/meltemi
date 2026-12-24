# context-projection — delta

## ADDED Requirements

### Requirement: El destino de usuario se resuelve por configuración

El archivo de instrucciones de ámbito usuario de una configuración SHALL resolverse
con el entorno con que esa configuración se lanza, no con el del daemon. WHERE ese
entorno mueve la carpeta del agente, el destino SHALL estar dentro de ella.

A cada destino SHALL llegar únicamente el bloque gestionado, con las reglas globales
del usuario, las de su agente y las de la configuración, ya resueltas. Cada destino
SHALL exigir su propio consentimiento registrado antes de la primera escritura: el
dado para una carpeta NO SHALL valer para otra.

El contrato SHALL ofrecer un verbo que entregue las reglas a un destino y responda
su ruta y su estado, consumible desde el escritorio, la TUI y la CLI.

#### Scenario: Una cuenta vinculada recibe las reglas en su carpeta

- **WHERE** una configuración se lanza con una carpeta propia y su destino tiene
  consentimiento
- **WHEN** se entregan sus reglas
- **THEN** el bloque gestionado SHALL escribirse en el archivo de instrucciones de
  esa carpeta
- **AND** el archivo de la carpeta predeterminada NO SHALL recibir las reglas
  propias de esa configuración

#### Scenario: El consentimiento de la carpeta predeterminada no vale para otra

- **WHERE** la persona consintió escribir en la carpeta predeterminada de un agente
- **WHEN** se entregan las reglas de otra configuración de ese agente
- **THEN** NO SHALL escribirse nada en la carpeta de esa configuración
- **AND** la respuesta SHALL decir que espera consentimiento y nombrar el archivo

#### Scenario: Lo que la persona escribió en el archivo de la cuenta se conserva

- **WHERE** el archivo de instrucciones de una configuración ya tiene contenido
  fuera del bloque gestionado
- **WHEN** se entregan sus reglas
- **THEN** ese contenido SHALL quedar intacto

### Requirement: El bloque de usuario se pone al día al arrancar una sesión

WHEN una sesión arranca o se retoma, el daemon SHALL compilar las reglas de usuario
de su configuración. WHERE el destino tiene consentimiento, SHALL reescribir el
bloque gestionado si cambió y SHALL registrar en la sesión la ruta y cuántas reglas
entregó. Sin consentimiento NO SHALL escribir, y SHALL registrar que las reglas no
llegaron y por qué. Arrancar una sesión NO SHALL escribir archivo alguno del
repositorio.

#### Scenario: Una regla nueva llega a la siguiente sesión sin proyectar a mano

- **WHERE** el destino de una configuración tiene consentimiento
- **WHEN** la persona añade una regla a esa configuración y arranca una sesión
- **THEN** el archivo de instrucciones de la configuración SHALL contener la regla
- **AND** el registro de la sesión SHALL decir que se entregó

#### Scenario: Sin consentimiento la sesión dice que sus reglas no llegaron

- **WHERE** el destino de una configuración no tiene consentimiento
- **WHEN** arranca una sesión con esa configuración
- **THEN** NO SHALL escribirse el archivo
- **AND** el registro de la sesión SHALL decir que las reglas de usuario no llegaron

#### Scenario: Arrancar una sesión no escribe en el repositorio

- **WHEN** arranca una sesión en un proyecto con reglas de proyecto sin proyectar
- **THEN** ningún archivo del repositorio SHALL cambiar por ese arranque
