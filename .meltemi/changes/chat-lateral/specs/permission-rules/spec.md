# permission-rules — delta

## ADDED Requirements

### Requirement: Una sesión lateral pregunta antes de tocar

Una sesión lateral SHALL correr con una postura fija: leer y buscar dentro del
árbol SHALL pasar, salvo los archivos que suelen guardar secretos; toda otra
petición SHALL escalar a una persona. Las reglas `allow` del usuario y del
proyecto NO SHALL conceder en ella, NO SHALL aceptar un modo de autonomía ni
reglas de sesión, y una regla `deny` SHALL denegar como en cualquier otra. Sus
peticiones SHALL entrar en la cola común, nombrando la sesión principal.

#### Scenario: Leer el proyecto pasa en la lateral

- **WHEN** una sesión lateral lee un archivo del árbol
- **THEN** SHALL concederse sin preguntar

#### Scenario: Una regla allow no concede en la lateral

- **WHERE** una regla del proyecto permite `npm test`
- **WHEN** una sesión lateral pide ejecutar `npm test`
- **THEN** la petición SHALL escalar a una persona

#### Scenario: La lateral no admite modo

- **WHEN** un cliente pide cambiar la autonomía de una sesión lateral
- **THEN** el daemon SHALL rehusar
- **AND** la postura de la lateral SHALL seguir igual

#### Scenario: El deny vale también en la lateral

- **WHERE** una regla del usuario deniega una ruta
- **WHEN** una sesión lateral pide leerla
- **THEN** la petición SHALL denegarse

#### Scenario: La petición nombra a la principal

- **WHEN** una sesión lateral espera una decisión
- **THEN** la entrada de la cola SHALL decir de qué sesión es lateral
