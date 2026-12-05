# gui-shell — delta

## ADDED Requirements

### Requirement: El escritorio avisa de versiones nuevas y las aplica

Cuando hay versiones nuevas de lo instalado, el escritorio SHALL decirlo en un aviso
que no desplace la vista, con la lista de piezas, sus versiones y un acceso a sus
novedades. Desde el aviso el usuario SHALL poder actualizar todo lo que se aplica desde
la app, y SHALL ver el comando de lo que se actualiza por un gestor. Ajustes SHALL
ofrecer la misma lista, la consulta manual y el interruptor que la apaga.

#### Scenario: El aviso dice qué y cómo

- **WHEN** hay versiones nuevas de lo instalado
- **THEN** el escritorio SHALL mostrar la lista con cada versión instalada y nueva
- **AND** SHALL ofrecer actualizar y ver las novedades

#### Scenario: Ajustes consulta cuando se le pide

- **WHEN** el usuario pide consultar desde Ajustes
- **THEN** el escritorio SHALL consultar y mostrar el resultado aunque ya lo hubiera hecho ese día
