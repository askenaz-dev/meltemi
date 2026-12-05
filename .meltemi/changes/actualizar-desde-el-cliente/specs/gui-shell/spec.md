# gui-shell — delta

## ADDED Requirements

### Requirement: El escritorio avisa de versiones nuevas y las aplica

Cuando hay versiones nuevas de lo instalado que se aplican desde la app, el
escritorio SHALL decirlo en un aviso flotante que no desplace la vista, con una
línea por pieza con su versión instalada y la nueva, y con un acceso a sus
novedades. Desde el aviso el usuario SHALL poder actualizar o descartarlo; un
aviso descartado NO SHALL volver hasta que aparezca otra versión. Ajustes SHALL
ofrecer la lista completa —también lo que se actualiza por un gestor, con su
comando, y lo que se actualiza solo—, la consulta manual y el interruptor que
apaga la consulta automática. La webview NO SHALL hacer peticiones de red para
nada de esto.

#### Scenario: El aviso dice qué y cómo

- **WHEN** hay versiones nuevas de lo instalado que se aplican desde la app
- **THEN** el escritorio SHALL mostrar una línea por pieza con su versión instalada y la nueva
- **AND** SHALL ofrecer actualizar, ver las novedades y descartarlo

#### Scenario: El aviso no mueve la vista

- **WHEN** el aviso aparece o desaparece
- **THEN** ningún otro elemento de la ventana SHALL cambiar de posición

#### Scenario: Descartado no vuelve con la misma versión

- **WHEN** el usuario descarta el aviso y la siguiente consulta encuentra las mismas versiones
- **THEN** el escritorio NO SHALL volver a mostrarlo

#### Scenario: Ajustes consulta cuando se le pide

- **WHEN** el usuario pide consultar desde Ajustes
- **THEN** el escritorio SHALL consultar y mostrar el resultado aunque ya lo hubiera hecho ese día o la consulta automática esté apagada

#### Scenario: La configuración apaga el interruptor

- **WHILE** `config.toml` apaga la consulta automática
- **THEN** Ajustes SHALL mostrar el interruptor apagado con esa razón
