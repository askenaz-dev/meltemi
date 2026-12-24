# mobile-companion — delta

## ADDED Requirements

### Requirement: La lista del compañero se lee como la barra del escritorio

La lista de sesiones del compañero SHALL llamarse Conversaciones y SHALL mostrar
cada una en dos líneas: su estado en glifo y su título, y debajo su agente, su
configuración y la edad o lo que espera, con palabras. SHALL ordenarlas por lo
que piden: primero las que esperan una decisión, luego las listas para una
instrucción, luego las que trabajan y al final las que están en pausa. Un cambio
de estado NO SHALL animar la lista.

#### Scenario: Lo que espera va primero

- **WHERE** hay una conversación que trabaja y otra que espera una decisión
- **THEN** la que espera una decisión SHALL listarse antes

#### Scenario: La fila dice lo que espera

- **WHEN** una conversación espera una decisión
- **THEN** su fila SHALL decirlo con glifo y palabra
