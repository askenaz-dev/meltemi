# acp-session — delta

## ADDED Requirements

### Requirement: Una sesión puede nacer al lado de otra

El arranque de una sesión SHALL admitir declararla lateral de otra y pedir con
qué contexto nace: el historial de la principal, un resumen de su registro o
ninguno. La respuesta SHALL decir qué contexto se aplicó. WHERE se pide el
historial y el agente no puede bifurcar, o el agente no es el de la principal,
el daemon SHALL aplicar el resumen y decirlo. El resumen SHALL componerse con
hechos del registro —las instrucciones de la persona, los archivos cambiados,
las decisiones de permiso y lo que espera respuesta— y NO SHALL escribirlo un
modelo. La sesión lateral SHALL registrar de cuál nació, y el listado SHALL
decirlo. Abrir una lateral NO SHALL interrumpir ni encolar nada en la principal,
y la principal NO SHALL recibir nada de la lateral.

Una lateral NO SHALL heredar la autonomía de la principal ni sus reglas de
sesión. SHALL poder convertirse en una sesión ordinaria, y desde entonces SHALL
regirse como tal conservando escrito su origen.

#### Scenario: La lateral dice de cuál nació

- **WHEN** se arranca una sesión como lateral de otra
- **THEN** sus metadatos y el listado de sesiones SHALL nombrar la principal

#### Scenario: Sin bifurcación se aplica el resumen y se dice

- **WHERE** el agente no anuncia que puede bifurcar
- **WHEN** se pide una lateral con el historial de la principal
- **THEN** la lateral SHALL arrancar con el resumen
- **AND** la respuesta SHALL decir que se aplicó el resumen

#### Scenario: El resumen cuenta hechos del registro

- **WHERE** la principal recibió dos instrucciones y cambió tres archivos
- **WHEN** se arranca una lateral con resumen
- **THEN** su primer mensaje SHALL contener las dos instrucciones y los tres archivos

#### Scenario: La principal sigue su turno

- **WHILE** la principal tiene un turno en curso
- **WHEN** se arranca una lateral y se le envía una pregunta
- **THEN** el turno de la principal SHALL continuar sin interrupción
- **AND** su cola NO SHALL recibir la pregunta

#### Scenario: La lateral no hereda la autonomía

- **WHERE** la principal corre en modo autónomo
- **WHEN** se arranca una lateral
- **THEN** la lateral NO SHALL estar en modo autónomo

#### Scenario: Convertirla la hace ordinaria

- **WHEN** la persona convierte una lateral en conversación
- **THEN** la sesión SHALL admitir los modos de autonomía
- **AND** sus metadatos SHALL conservar de cuál nació
