# mobile-companion — delta

## ADDED Requirements

### Requirement: El teléfono decide viendo lo mismo

Una petición en el compañero SHALL mostrar el comando o el cambio que se aprueba, con
su proyecto y su agente, y SHALL ofrecer las mismas reglas que el escritorio. Una
regla de proyecto SHALL pedir una segunda confirmación. Los controles SHALL medir al
menos 48 píxeles de alto y separarse al menos 8.

#### Scenario: Se ve el cambio antes de aprobar
- **WHEN** un agente pide escribir un archivo y se abre la petición en el teléfono
- **THEN** SHALL verse el extracto del cambio y cuántas líneas faltan

#### Scenario: Permitir en la sesión desde el teléfono
- **WHEN** la persona elige permitir en la sesión
- **THEN** la regla SHALL regir en la sesión del equipo
- **AND** la siguiente petición igual NO SHALL llegar al teléfono

### Requirement: La autonomía se ve y se cambia desde el teléfono

El compañero SHALL mostrar la autonomía de una sesión viva y SHALL permitir
cambiarla. Subirla SHALL pedir confirmación.

#### Scenario: Bajar es inmediato y subir se confirma
- **WHEN** la persona pasa una sesión de «Según tus reglas» a «Autónomo»
- **THEN** el compañero SHALL pedir confirmación con lo que dejará pasar
- **AND** volver a «Pregunta todo» NO SHALL pedirla
