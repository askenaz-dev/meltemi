# mobile-companion — delta

## ADDED Requirements

### Requirement: El compañero lee y sigue los laterales que existen

Una sesión abierta en el compañero SHALL listar sus chats laterales y SHALL
permitir abrir uno, leerlo y seguir escribiendo en él. El compañero SHALL decir
de qué conversación es lateral y con qué contexto nació. El compañero NO SHALL
ofrecer crear un lateral. Una petición de permiso de un lateral SHALL decidirse
como cualquier otra, nombrando su conversación.

#### Scenario: El lateral se abre desde su sesión

- **WHERE** una sesión tiene un chat lateral
- **WHEN** la persona lo abre en el compañero
- **THEN** SHALL ver su conversación y de qué sesión es lateral

#### Scenario: El compañero no crea laterales

- **WHEN** la persona abre una sesión sin laterales en el compañero
- **THEN** el compañero NO SHALL ofrecer crear uno
