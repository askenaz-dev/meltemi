# gui-shell — delta

## ADDED Requirements

### Requirement: Los mensajes del agente se leen con su formato

La conversación SHALL mostrar los mensajes del agente con el formato Markdown que
traen: encabezados, énfasis, listas, citas, tablas y código, con un control para copiar
cada bloque de código. El usuario SHALL poder ver un turno como texto sin formato. El
HTML de un mensaje SHALL mostrarse como texto, y NO SHALL seguirse enlace alguno ni
pedirse imagen alguna a un origen remoto.

#### Scenario: El mensaje se lee con su formato

- **WHEN** el agente responde en Markdown
- **THEN** la conversación SHALL mostrarlo con su formato
- **AND** SHALL ofrecer verlo como texto

#### Scenario: El HTML de un mensaje se ve como texto

- **WHEN** un mensaje contiene etiquetas HTML
- **THEN** SHALL mostrarse escritas, sin efecto alguno

#### Scenario: Un mensaje a medias se lee sin saltos

- **WHILE** un mensaje todavía llega
- **THEN** lo que aún no cerró su formato SHALL leerse como texto
