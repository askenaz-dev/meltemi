# tui-shell — delta

## ADDED Requirements

### Requirement: El terminal revisa las reglas que trae un proyecto

La paleta SHALL ofrecer las reglas del proyecto en curso: una lista con el estado de
cada una en símbolo con gemelo ASCII y palabra —espera, aceptada o deniega—, en
palabras y con su archivo. Desde ella la persona SHALL poder aceptar las que
esperan, con una confirmación que diga cuántas y nombre la que no lleva comando ni
ruta; aceptar o dejar una sola; y retirar una aceptada. La bandeja SHALL decir,
junto a una petición que una regla sin aceptar habría concedido, que es así, y
SHALL ofrecer una tecla anunciada que lleve a la lista.

#### Scenario: La paleta lista las reglas con su estado
- **WHEN** la persona pide las reglas del proyecto en la paleta
- **THEN** la TUI SHALL mostrar cada regla con su estado en símbolo y palabra

#### Scenario: Aceptar desde el terminal se confirma
- **WHEN** la persona pide aceptar las reglas que esperan
- **THEN** la TUI SHALL pedir una confirmación que diga cuántas son
- **AND** SHALL aceptar solo cuando la persona confirma

#### Scenario: La bandeja dice que una regla espera
- **WHEN** la petición elegida la habría concedido una regla sin aceptar
- **THEN** la bandeja SHALL decirlo y anunciar la tecla que lleva a las reglas
