# mobile-companion — delta

## ADDED Requirements

### Requirement: El compañero nombra la configuración por su nombre

Donde el compañero muestra con qué corrió una sesión —su cabecera y cada petición de
permiso— SHALL mostrar el agente y el nombre visible de su configuración. WHERE la
configuración ya no existe SHALL mostrar su identificador. El compañero NO SHALL
ofrecer crear, renombrar ni quitar configuraciones.

#### Scenario: La petición dice el nombre de la configuración

- **WHERE** una sesión corre con la configuración `trabajo`, llamada «Cliente A»
- **WHEN** su petición de permiso llega al teléfono
- **THEN** la petición SHALL decir el agente y «Cliente A»

#### Scenario: El compañero no gestiona la flota

- **WHEN** se recorren los destinos del compañero
- **THEN** ninguno SHALL ofrecer crear, renombrar ni quitar una configuración
