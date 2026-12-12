# edit-surface — delta

## ADDED Requirements

### Requirement: Los diagramas se ven y se revisan; se editan en Diagrams

Las superficies del IDE SHALL mostrar un diagrama de Meltemi Diagrams como una
imagen producida por la herramienta de Diagrams que el usuario tiene instalada.
El IDE NO SHALL embeber el visor ni el lienzo de Diagrams, y NO SHALL ofrecer la
edición de un diagrama.

Toda vista de un diagrama SHALL ofrecer abrirlo en Diagrams para editarlo.

Dibujar un diagrama NO SHALL requerir una cuenta ni acceso a la red. Lo que
exija una cuenta de Diagrams SHALL hacerlo la herramienta del usuario con la
sesión del usuario, nunca el daemon.

Si la herramienta de Diagrams no está instalada o no alcanza la versión mínima,
la superficie SHALL decirlo con su remedio y NO SHALL ocultar el archivo.

#### Scenario: Un diagrama se ve sin cuenta y sin red

- **WHEN** se abre un archivo de diagrama de un proyecto registrado
- **AND** la herramienta de Diagrams está instalada
- **THEN** la superficie SHALL mostrar su dibujo
- **AND** el daemon NO SHALL abrir ninguna conexión de red

#### Scenario: Editar lleva a Diagrams

- **WHEN** se ve un diagrama en el IDE
- **THEN** la superficie SHALL ofrecer abrirlo en Diagrams
- **AND** NO SHALL ofrecer editarlo en el IDE

#### Scenario: Sin la herramienta, se dice qué falta

- **IF** la herramienta de Diagrams no está instalada o es anterior a la versión
  mínima
- **THEN** la superficie SHALL decir qué falta y cómo obtenerlo
- **AND** el archivo SHALL seguir pudiendo abrirse como texto
