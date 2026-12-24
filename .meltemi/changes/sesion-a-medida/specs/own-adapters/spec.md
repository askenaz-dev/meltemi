# own-adapters — delta

## ADDED Requirements

### Requirement: El adaptador reenvía lo que el CLI anunció haber cargado

WHEN el CLI pilotado anuncia en su evento inicial los servidores MCP que conectó, con
su estado, y las skills y los plugins que cargó, el adaptador SHALL reenviarlo a la
sesión como metadatos del protocolo, sin interpretarlo. Lo reenviado SHALL acotarse
en cantidad y en largo. WHEN el evento no trae esos campos, el adaptador NO SHALL
inventarlos. El adaptador NO SHALL leer archivo alguno de configuración del CLI para
obtenerlos.

#### Scenario: Los servidores anunciados llegan a la sesión con su estado

- **WHEN** el CLI anuncia un servidor conectado y otro que falló
- **THEN** la sesión SHALL recibir los dos nombres con su estado

#### Scenario: Un evento inicial sin esos campos no inventa nada

- **WHEN** el evento inicial no anuncia servidores ni skills
- **THEN** la sesión NO SHALL recibir lista alguna
- **AND** el turno SHALL correr

### Requirement: Las skills elegidas viajan como un plugin de la sesión

WHEN una sesión trae skills elegidas, el adaptador SHALL copiarlas al directorio
privado de la sesión y SHALL entregarlas al CLI por su canal documentado para cargar
un plugin en una sola sesión. NO SHALL escribir en la carpeta de configuración del
CLI. Al copiar NO SHALL seguir un enlace que salga de la carpeta de la skill. WHEN el
CLI no anuncia el plugin o alguna de sus skills, el adaptador SHALL decir cuál faltó
y NO SHALL rehusar el turno.

El adaptador SHALL anunciar por capacidad que sabe entregar skills por sesión; sin
ese anuncio el daemon NO SHALL pedírselo.

#### Scenario: La skill elegida queda disponible en la sesión

- **WHEN** una sesión arranca con una skill elegida
- **THEN** el CLI SHALL anunciar esa skill entre las cargadas

#### Scenario: El plugin de la sesión no toca la carpeta del CLI

- **WHEN** una sesión arranca con skills elegidas
- **THEN** la carpeta de configuración del CLI NO SHALL cambiar por ello

#### Scenario: Un enlace que sale de la carpeta no se copia

- **WHERE** la carpeta de una skill contiene un enlace a un archivo de fuera
- **WHEN** el adaptador la copia
- **THEN** el destino del enlace NO SHALL copiarse

#### Scenario: Una skill no anunciada se dice y no detiene el turno

- **WHEN** el CLI no anuncia una de las skills entregadas
- **THEN** la sesión SHALL recibir cuál faltó
- **AND** el turno SHALL correr

### Requirement: El adaptador excluye los servidores ajenos cuando la sesión lo pide

WHERE el CLI documenta cómo usar únicamente los servidores MCP que se le entregan al
lanzarlo, el adaptador SHALL anunciar esa capacidad y SHALL aplicarla cuando la
sesión lo pide. El canal de permisos de la sesión SHALL seguir disponible con la
exclusión activa. Sin petición de la sesión, el adaptador NO SHALL excluir nada.

#### Scenario: Con la exclusión pedida el CLI solo usa la lista de la sesión

- **WHERE** el CLI tiene un servidor en su propia configuración
- **WHEN** una sesión arranca pidiendo la exclusión
- **THEN** el CLI NO SHALL anunciar ese servidor

#### Scenario: El canal de permisos sobrevive a la exclusión

- **WHEN** una sesión arranca pidiendo la exclusión y el agente pide un permiso
- **THEN** la petición SHALL llegar al daemon como en cualquier sesión

#### Scenario: Sin petición no se excluye nada

- **WHEN** una sesión arranca sin pedir la exclusión
- **THEN** el adaptador SHALL lanzar el CLI como hasta ahora
