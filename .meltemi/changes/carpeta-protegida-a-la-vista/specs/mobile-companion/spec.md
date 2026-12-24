# mobile-companion — delta

## ADDED Requirements

### Requirement: El teléfono dice la causa probable de una escritura que falló

La conversación de una sesión en el compañero SHALL mostrar, bajo una escritura
fallida que el registro acompaña de su causa probable, esa causa con la carpeta
protegida y el ejecutable, y SHALL decir que se arregla en el equipo. El compañero
NO SHALL avisar al abrir un proyecto ni ofrecer el diagnóstico, y NO SHALL ofrecer
ningún control sobre la protección.

#### Scenario: El teléfono explica el fallo sin ofrecer arreglarlo
- **WHEN** se lee en el teléfono una sesión cuyo registro acompaña una escritura fallida de su causa probable
- **THEN** SHALL verse el motivo del agente y, debajo, la causa probable
- **AND** SHALL decir que se arregla en el equipo, sin acción alguna
