# gui-shell — delta

## ADDED Requirements

### Requirement: El transcript se lee una vez y crece por el final

El transcript de una sesión abierta SHALL contener todas las líneas de su
registro, una sola vez cada una y en su orden. Refrescar la lista de sesiones,
cambiar el estado de la sesión o recuperar la conexión NO SHALL reemplazar lo ya
mostrado: lo nuevo SHALL añadirse al final.

#### Scenario: Refrescar la lista no toca el transcript

- **WHILE** una sesión está abierta y su registro no creció
- **WHEN** la lista de sesiones se refresca
- **THEN** la superficie NO SHALL volver a leer el registro

#### Scenario: Una sesión larga se lee entera

- **WHEN** el registro ocupa más de una página del daemon
- **THEN** el transcript SHALL contener todas sus líneas

#### Scenario: Un corte no deja huecos ni repite eventos

- **WHEN** la conexión se pierde y se recupera
- **THEN** lo ocurrido durante el corte SHALL aparecer después de su marca
- **AND** ningún evento SHALL aparecer dos veces

### Requirement: La posición de lectura es del lector

Mientras el lector está al final del transcript, la superficie SHALL mantener el
final a la vista aunque cambie el alto del contenido o del panel. Mientras lee
más arriba, la llegada de eventos NO SHALL mover su posición y SHALL decirse
cuántos llegaron.

#### Scenario: Quien está al final sigue al final

- **WHILE** el lector está al final del transcript
- **WHEN** el contenido crece o el panel cambia de alto
- **THEN** el final SHALL seguir a la vista

#### Scenario: Quien lee más arriba no se mueve

- **WHILE** el lector está más arriba del final
- **WHEN** llegan eventos
- **THEN** su posición NO SHALL cambiar
- **AND** la superficie SHALL decir cuántos llegaron

### Requirement: La pantalla de sesión conserva sus medidas

La cabecera de la sesión SHALL ocupar una sola fila en todo ancho que la ventana
admite, cediendo primero lo menos importante. El compositor SHALL reservar su
alto antes de conocer la sesión. El documento NO SHALL poder desplazarse, y el
arranque NO SHALL mostrar una vista distinta de la que abre.

#### Scenario: La cabecera cabe en una fila

- **WHEN** la ventana tiene su ancho mínimo
- **THEN** la cabecera SHALL ocupar una sola fila
- **AND** el estado de la sesión y la acción de cancelar SHALL seguir a la vista

#### Scenario: El compositor nace con su alto

- **WHEN** se abre una sesión recién iniciada cuya ficha todavía no llegó
- **THEN** el transcript SHALL tener el mismo alto que tendrá cuando llegue

#### Scenario: El documento no se desplaza

- **WHEN** un control se enfoca o se lleva a la vista
- **THEN** el documento NO SHALL desplazarse

#### Scenario: El arranque no pasa por otra vista

- **WHEN** la aplicación abre y todavía no sabe qué vista recuperar
- **THEN** NO SHALL mostrar los ajustes en su lugar
