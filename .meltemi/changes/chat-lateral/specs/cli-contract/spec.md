# cli-contract — delta

## ADDED Requirements

### Requirement: Verbo para preguntar al lado de una sesión

La gramática SHALL ofrecer `ask <sesión> <pregunta>`, que abre una sesión
lateral de la nombrada, le envía la pregunta, imprime la respuesta y la deja en
pausa. SHALL aceptar `--agent` para elegir otro agente y `--context
fork|summary|none`. La salida de error SHALL decir qué contexto se aplicó cuando
no es el pedido. WHERE no hay terminal, una petición de permiso de la lateral
SHALL rehusarse y el binario SHALL salir con un código propio.

#### Scenario: ask imprime la respuesta

- **WHEN** se invoca `ask <sesión> "¿qué hace esta función?"`
- **THEN** la salida SHALL ser la respuesta del agente
- **AND** la sesión principal NO SHALL recibir la pregunta

#### Scenario: ask dice el contexto que se aplicó

- **WHEN** se invoca `ask <sesión> <pregunta> --context fork` y el agente no puede bifurcar
- **THEN** la salida de error SHALL decir que se aplicó el resumen

#### Scenario: Sin terminal no se concede nada

- **WHERE** no hay terminal
- **WHEN** la lateral pide editar un archivo
- **THEN** la petición SHALL rehusarse
- **AND** el binario SHALL salir con su código de petición rehusada
