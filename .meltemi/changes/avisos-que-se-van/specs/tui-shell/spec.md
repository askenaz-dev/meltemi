# tui-shell — delta

## MODIFIED Requirements

### Requirement: Aviso de vencimiento de permisos
El shell SHALL superficializar de forma ruidosa toda auto-denegación por
vencimiento de permiso —el daemon deniega la petición al vencer su plazo y notifica
el vencimiento (`permission/timeout`)— mediante un aviso que MUST NOT descartarse
en silencio: al retirarse de la línea de alerta SHALL seguir en la lista de avisos
como no visto hasta que la persona la abra. La mecánica de la cola de la bandeja y
de las decisiones aprobar/denegar es interior de la bandeja de permisos (#9), fuera
de este alcance.

#### Scenario: Vencimiento anunciado
- **WHEN** una petición pendiente vence y el daemon la deniega por plazo
- **THEN** el shell SHALL mostrar un aviso etiquetado con la sesión y la operación afectadas
- **AND** al retirarse SHALL conservarlo en la lista de avisos como no visto

#### Scenario: Bandeja vaciada por vencimientos en ausencia
- **WHEN** todas las peticiones pendientes vencen mientras el usuario está en otra vista
- **THEN** el contador del chrome SHALL reflejar cero pendientes
- **AND** SHALL conservar el aviso de los vencimientos ocurridos

## ADDED Requirements

### Requirement: El aviso del shell caduca y queda en su lista

La línea de alerta del shell SHALL mostrar un aviso durante la vida configurada
por el usuario y después SHALL retirarlo. La vida SHALL ser de 10 segundos por
defecto y SHALL poder desactivarse. El shell SHALL ofrecer una lista de avisos
acotada, con su cuenta de no vistos en el pie, y abrirla SHALL darlos por
vistos. Una señal de mayor prioridad SHALL seguir mostrándose antes que un
aviso.

#### Scenario: El aviso deja la línea de alerta

- **WHERE** la vida configurada es de 10 segundos
- **WHEN** pasan 10 segundos desde un aviso
- **THEN** la línea de alerta NO SHALL mostrarlo

#### Scenario: La lista conserva lo que se fue

- **WHEN** un aviso se retira de la línea de alerta
- **THEN** la lista de avisos SHALL contenerlo
- **AND** el pie SHALL contarlo como no visto

#### Scenario: La lista no crece sin tope

- **WHEN** llegan más avisos que el tope de la lista
- **THEN** los más antiguos SHALL salir de ella
