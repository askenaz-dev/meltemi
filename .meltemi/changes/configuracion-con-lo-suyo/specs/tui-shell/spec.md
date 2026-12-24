# tui-shell — delta

## ADDED Requirements

### Requirement: La configuración se lee y se ajusta desde el terminal

La vista Flota de la TUI SHALL decir el acceso de cada configuración en su fila, y
una de clave de API SHALL decir con palabras que cobra por uso. Su detalle SHALL
mostrar la carpeta, las reglas que rigen con su ámbito, el estado del destino y los
valores por defecto, con las mismas palabras que el escritorio. La paleta SHALL
ofrecer cambiar el acceso y los valores por defecto de una configuración y entregar
sus reglas; el nombre de una variable SHALL viajar al daemon tal como se escribió.
NO SHALL ofrecer el modo sin preguntas como valor por defecto.

#### Scenario: La fila de una configuración de clave dice que cobra por uso en el terminal

- **WHEN** la vista Flota lista una configuración de clave de API
- **THEN** su fila SHALL decir con palabras que cobra por uso

#### Scenario: El detalle del terminal muestra el destino de las reglas

- **WHEN** se abre el detalle de una configuración en la TUI
- **THEN** SHALL verse cada regla con su ámbito
- **AND** SHALL verse si las reglas se escribieron, y en qué archivo

#### Scenario: Entregar reglas desde la paleta pide el permiso nombrando el archivo

- **WHERE** el destino de una configuración no tiene consentimiento
- **WHEN** la persona pide entregar sus reglas desde la paleta
- **THEN** el shell SHALL nombrar el archivo y pedir confirmación antes de escribir
