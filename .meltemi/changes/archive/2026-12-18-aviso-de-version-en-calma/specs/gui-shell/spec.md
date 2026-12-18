# gui-shell — delta

## MODIFIED Requirements

### Requirement: El escritorio avisa de versiones nuevas y las aplica

Cuando hay versiones nuevas de lo instalado que se aplican desde la app, el
escritorio SHALL decirlo en un aviso flotante que no desplace la vista ni tape el
compositor de una sesión, con una línea por pieza con su versión instalada y la
nueva, y con un acceso a sus novedades. Desde el aviso el usuario SHALL poder actualizar o dejarlo para más tarde;
un aviso dejado para más tarde NO SHALL volver a abrirse solo hasta que aparezca otra
versión, y mientras siga pendiente SHALL quedar a mano en la barra de estado. La
franja superior NO SHALL llevar un control permanente de actualización. Ajustes SHALL
ofrecer la lista completa —también lo que se actualiza por un gestor, con su
comando, y lo que se actualiza solo—, la consulta manual y el interruptor que
apaga la consulta automática. La webview NO SHALL hacer peticiones de red para
nada de esto.

#### Scenario: El aviso dice qué y cómo

- **WHEN** hay versiones nuevas de lo instalado que se aplican desde la app
- **THEN** el escritorio SHALL mostrar una línea por pieza con su versión instalada y la nueva
- **AND** SHALL ofrecer actualizar, ver las novedades y dejarlo para más tarde

#### Scenario: El aviso no mueve la vista

- **WHEN** el aviso aparece o desaparece
- **THEN** ningún otro elemento de la ventana SHALL cambiar de posición

#### Scenario: El aviso no tapa dónde se escribe ni se decide

- **WHEN** el aviso se muestra con una sesión al frente
- **THEN** NO SHALL cubrir su compositor ni las opciones de un permiso que espera

#### Scenario: Descartado no vuelve con la misma versión

- **WHEN** el usuario deja el aviso para más tarde y la siguiente consulta encuentra las mismas versiones
- **THEN** el escritorio NO SHALL volver a abrirlo solo

#### Scenario: Lo pendiente queda en la barra de estado

- **WHILE** hay una versión nueva que se aplica desde la app y la tarjeta está cerrada
- **THEN** la barra de estado SHALL decirlo con palabras
- **AND** activarlo SHALL volver a abrir la tarjeta

#### Scenario: Sin versión nueva no hay control

- **WHEN** todo lo instalado está al día
- **THEN** ni la franja superior ni la barra de estado SHALL mostrar un control de actualización

#### Scenario: Ajustes consulta cuando se le pide

- **WHEN** el usuario pide consultar desde Ajustes
- **THEN** el escritorio SHALL consultar y mostrar el resultado aunque ya lo hubiera hecho ese día o la consulta automática esté apagada

#### Scenario: La configuración apaga el interruptor

- **WHILE** `config.toml` apaga la consulta automática
- **THEN** Ajustes SHALL mostrar el interruptor apagado con esa razón
