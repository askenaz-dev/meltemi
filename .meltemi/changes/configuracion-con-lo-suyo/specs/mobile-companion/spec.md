# mobile-companion — delta

## ADDED Requirements

### Requirement: El compañero dice si una sesión cobra por uso

Donde el compañero nombra la configuración de una sesión —en su cabecera y en una
petición que espera decisión— SHALL decir con palabras que cobra por uso cuando esa
configuración es de clave de API. El compañero NO SHALL ofrecer declarar el acceso,
nombrar una variable ni cambiar los valores por defecto de una configuración:
equipar la flota no es monitorear, aprobar, revisar ni dirigir.

#### Scenario: Una sesión de clave se lee como de cobro por uso en el teléfono

- **WHEN** se abre en el compañero una sesión cuya configuración es de clave de API
- **THEN** la cabecera SHALL decir la configuración y que cobra por uso

#### Scenario: El teléfono no edita una configuración

- **WHEN** se muestra en el compañero la configuración de una sesión
- **THEN** NO SHALL ofrecerse control alguno para cambiar su acceso ni sus valores
