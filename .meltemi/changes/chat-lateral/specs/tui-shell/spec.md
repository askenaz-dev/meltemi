# tui-shell — delta

## ADDED Requirements

### Requirement: El chat lateral se abre desde la vista de la sesión

La vista de una sesión SHALL ofrecer, con una tecla anunciada en el pie, abrir
un chat lateral y volver de él. El shell SHALL decir en la cabecera del lateral
de qué sesión es y con qué contexto nació, y la lista de sesiones SHALL anidarlo
bajo su principal.

#### Scenario: La tecla abre el lateral y volver regresa

- **WHEN** la persona abre un chat lateral y después vuelve
- **THEN** SHALL quedar en la vista de la sesión principal, donde estaba

#### Scenario: La cabecera dice el contexto

- **WHEN** un lateral nace con un resumen
- **THEN** su cabecera SHALL decirlo con palabras
