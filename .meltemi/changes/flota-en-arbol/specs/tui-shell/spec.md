# tui-shell — delta

## MODIFIED Requirements

### Requirement: Vínculo de suscripción en el shell

El shell interactivo SHALL ofrecer el vínculo de suscripción desde la paleta de
comandos con captura verbatim de sus argumentos: el primero es el agente y todo lo
demás es el nombre, que MUST llegar al daemon exactamente como se escribió, con sus
mayúsculas y sus espacios, sin la minusculización de la línea de paleta. El campo de
captura SHALL mostrar el identificador que el daemon derivará antes de confirmar. La
paleta SHALL ofrecer también renombrar y quitar una configuración por su
identificador. El resultado —la configuración creada con su identificador y cómo
iniciar sesión en ella, o el rehúso— SHALL quedar visible en los avisos del shell, y
el rehúso SHALL decirse en el idioma del shell cuando el daemon declara su motivo.

#### Scenario: El verbo de vínculo captura el nombre tal cual

- **WHEN** el usuario invoca el verbo de vínculo desde la paleta y escribe
  `claude-code Cuenta del trabajo` en el campo de captura
- **THEN** el nombre SHALL viajar al daemon como «Cuenta del trabajo»
- **AND** el aviso SHALL traer su identificador y cómo iniciar sesión en ella

#### Scenario: El identificador se ve antes de confirmar

- **WHILE** el usuario escribe el nombre en el campo de captura
- **THEN** el campo SHALL mostrar el identificador que el daemon derivaría
- **AND** NO SHALL haberse creado nada

#### Scenario: El rehúso llega en el idioma del shell

- **IF** el vínculo rehúsa con un motivo declarado
- **THEN** el aviso del shell SHALL decirlo en el idioma del shell
- **AND** el shell MUST NOT descartar en silencio lo escrito

#### Scenario: Renombrar desde la paleta conserva el identificador

- **WHEN** el usuario renombra una configuración desde la paleta
- **THEN** la vista Flota SHALL mostrar el nombre nuevo con el mismo identificador
