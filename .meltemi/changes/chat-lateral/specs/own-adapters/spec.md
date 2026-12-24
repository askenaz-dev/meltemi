# own-adapters — delta

## ADDED Requirements

### Requirement: Bifurcar una conversación es una capacidad anunciada

Un adaptador propio SHALL anunciar si su agente puede abrir una conversación
nueva que parte del historial de otra, y SHALL hacerlo solo ante una petición
que lo pida expresamente. Reanudar una sesión NO SHALL bifurcarla. La
bifurcación SHALL usar el medio oficial del CLI del agente y NO SHALL leer ni
copiar los archivos privados en que el agente guarda sus conversaciones. WHERE
el agente no lo ofrece, o no puede hacerlo sobre una conversación que sigue
viva, el adaptador NO SHALL anunciar la capacidad.

#### Scenario: Reanudar no bifurca

- **WHEN** el daemon pide reanudar una sesión
- **THEN** el adaptador SHALL continuar esa misma conversación del agente

#### Scenario: Bifurcar deja intacta la original

- **WHEN** el daemon pide una conversación bifurcada de otra
- **THEN** el agente SHALL tener una conversación nueva con ese historial
- **AND** la original SHALL conservar su identificador y su historial

#### Scenario: Sin la capacidad no se anuncia

- **WHERE** el CLI del agente no ofrece bifurcar
- **THEN** el adaptador NO SHALL anunciar la capacidad
