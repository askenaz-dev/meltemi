# mobile-companion — delta

## ADDED Requirements

### Requirement: Lista de entrega de diseño del compañero

Toda pantalla nueva o modificada del compañero móvil SHALL cumplir la sección
móvil de la lista de entrega de diseño publicada en
`docs/ux/lista-de-entrega.md`.

Todo control táctil SHALL ofrecer un objetivo de al menos 48 dp en Android, con
al menos 8 dp de separación respecto de otro control. Un control NO SHALL
quedar bajo la barra de estado, el recorte de la pantalla ni la barra de gestos
del sistema.

La pantalla SHALL poder usarse a 375 píxeles de ancho y en apaisado, y con el
tamaño de texto del sistema al máximo sin recortar ni solapar texto.

Una acción destructiva o de rechazo NO SHALL ocupar la posición de reposo del
pulgar y SHALL pedir confirmación cuando su efecto no se pueda deshacer.

Volver atrás SHALL restaurar la posición de desplazamiento y el estado de la
pantalla anterior.

#### Scenario: Todo control táctil mide lo que debe

- **WHEN** se mide cada control accionable de una pantalla del compañero a 375
  píxeles de ancho
- **THEN** su objetivo táctil SHALL medir al menos 48 dp de lado
- **AND** SHALL distar al menos 8 dp de cualquier otro control

#### Scenario: Nada queda bajo las barras del sistema

- **WHEN** la pantalla se muestra en un dispositivo con recorte y navegación por
  gestos
- **THEN** ningún control accionable SHALL solaparse con la barra de estado, el
  recorte ni la barra de gestos

#### Scenario: El texto más grande no rompe la pantalla

- **WHILE** el tamaño de texto del sistema está al máximo
- **WHEN** se abre una pantalla del compañero
- **THEN** ningún texto SHALL quedar recortado ni solapado con otro

#### Scenario: Lo destructivo no descansa bajo el pulgar

- **WHEN** una pantalla ofrece denegar, revertir o descartar
- **THEN** esa acción NO SHALL ocupar la posición de la acción principal
- **AND** SHALL pedir confirmación si su efecto no se puede deshacer

#### Scenario: Volver conserva dónde se estaba

- **WHEN** el usuario abre una sesión desde la lista y vuelve atrás
- **THEN** la lista SHALL mostrarse en la misma posición de desplazamiento
