# gui-shell — delta

## MODIFIED Requirements

### Requirement: Las pestañas abiertas se gobiernan desde la barra

La barra lateral SHALL tener una sección propia para las pestañas de sesión
abiertas, con la cuenta siempre a la vista. La sección SHALL plegarse y desplegarse
desde su título, SHALL nacer plegada y SHALL recordar la elección. Desplegada, SHALL
listar las pestañas en el mismo orden que la tira. Activar una fila SHALL
traer su pestaña al frente; cada fila SHALL ofrecer un control de cierre con
nombre accesible, y `Delete` sobre una fila enfocada SHALL cerrarla. Cerrar
desde la barra SHALL comportarse como cerrar desde la tira: el foco cae en la
vecina y, sin ninguna, queda la lista. La fila de la pestaña que está al frente
SHALL marcarse por forma y palabra. Cerrar una pestaña NO SHALL terminar la
sesión: sigue en su cubeta. Con la barra plegada a riel la sección NO SHALL
dibujarse y la tira SHALL seguir siendo el camino a cada pestaña.

#### Scenario: Seleccionar en la barra trae la pestaña al frente

- **WHEN** hay dos pestañas abiertas y se activa en la barra la que no está al
  frente
- **THEN** esa pestaña SHALL pasar al frente en la tira
- **AND** su fila SHALL quedar marcada como la actual

#### Scenario: Cerrar desde la barra cae en la vecina

- **WHEN** se cierra desde la barra la pestaña que está al frente
- **THEN** el foco SHALL pasar a la vecina de la izquierda, o a la última si no
  la hay
- **AND** si no queda ninguna SHALL quedar la lista en pantalla

#### Scenario: Cerrar no es olvidar

- **WHEN** se cierra desde la barra la pestaña de una sesión que trabaja
- **THEN** la sesión SHALL seguir en su cubeta con su estado
- **AND** activarla SHALL volver a abrir su pestaña con su lectura

#### Scenario: Plegada, la tira sigue siendo el camino

- **WHEN** la barra está plegada a riel
- **THEN** la sección de pestañas abiertas NO SHALL dibujarse
- **AND** cada pestaña SHALL seguir alcanzable desde la tira con el teclado

#### Scenario: La sección nace plegada y recuerda la elección

- **WHEN** hay pestañas abiertas y el usuario nunca desplegó la sección
- **THEN** la barra SHALL mostrar su título con la cuenta, sin las filas
- **AND** al desplegarla SHALL seguir desplegada la próxima vez que se abra la
  aplicación
