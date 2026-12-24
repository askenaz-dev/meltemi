# session-history — delta

## ADDED Requirements

### Requirement: El acceso con que corrió una sesión queda en sus metadatos

Los metadatos de cada sesión SHALL registrar el acceso que su configuración declaró
—la sesión iniciada o una clave de API— y el listado por contrato SHALL exponerlo.
WHERE el índice falte, el acceso MUST reconstruirse desde el evento de resolución
del registro. Los metadatos MUST NOT contener la clave, el valor de variable alguna
ni material de autenticación (constitución §2).

#### Scenario: Una sesión de clave se lista como de cobro por uso

- **WHEN** una sesión se lanza con una configuración que declara clave de API
- **THEN** sus metadatos SHALL registrar ese acceso
- **AND** el listado por contrato SHALL exponerlo

#### Scenario: El acceso se reconstruye desde el registro

- **WHEN** el índice de sesiones falta y el registro conserva el evento de resolución
- **THEN** el acceso de la sesión SHALL reconstruirse desde ese evento

#### Scenario: El listado de una sesión de clave no lleva la clave

- **WHEN** una sesión de clave se lista o se inspecciona
- **THEN** la respuesta SHALL llevar el acceso declarado
- **AND** SHALL NOT incluir el valor de la clave ni el de variable alguna
