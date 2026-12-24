# own-adapters — delta

## ADDED Requirements

### Requirement: El adaptador declara las herramientas internas por lista cerrada

Un adaptador propio SHALL declarar en la petición de permiso que una herramienta es
interna del agente solo cuando su nombre es igual a uno de una lista cerrada que el
adaptador lleva consigo. La comparación MUST ser de igualdad exacta: NO SHALL
usar prefijos, patrones ni nada que el agente, la herramienta o un servidor digan
de sí mismos. Cada nombre de la lista SHALL corresponder a una herramienta medida
con el CLI real, que no lee ni escribe archivos del usuario, no ejecuta comandos,
no sale a la red y no cambia lo que el agente tiene permitido.

El adaptador SHALL declarar interna una llamada solo cuando, además del nombre,
sus argumentos tienen la forma que se midió para esa herramienta: los argumentos
medidos, con el tipo medido, y ningún otro. Una llamada de una herramienta de la
lista con otra forma SHALL viajar sin la declaración.

La declaración SHALL viajar junto a la clase de la herramienta, que NO SHALL
cambiar por ella. La petición declarada SHALL llevar el nombre de la herramienta
como título y sus argumentos tal como llegaron, y NO SHALL llevar lugares ni nada
que mostrar. El adaptador SHALL seguir relevando la petición al proxy y NO
SHALL contestarla por su cuenta. NO SHALL declarar interna una herramienta de un
servidor MCP, la que lanza un subagente, la que carga una skill ni una pregunta
del agente a la persona. WHERE el CLI pilotado no somete sus herramientas internas
a aprobación, la lista SHALL estar vacía.

#### Scenario: Una herramienta de la lista viaja declarada
- **WHEN** el CLI pilotado pide permiso para una herramienta cuyo nombre está en la lista
- **THEN** la petición SHALL llegar al proxy declarada como interna
- **AND** SHALL conservar la clase que tenía

#### Scenario: Una herramienta que el adaptador no conoce no se declara
- **WHEN** el CLI pilotado pide permiso para una herramienta que no está en la lista
- **THEN** la petición SHALL llegar sin esa declaración

#### Scenario: Una herramienta de la lista con otros argumentos no se declara
- **WHEN** el CLI pilotado pide permiso para una herramienta de la lista con un argumento que no se midió, o con uno medido de otra forma
- **THEN** la petición SHALL llegar sin esa declaración

#### Scenario: Un nombre parecido no basta
- **WHEN** llega una herramienta cuyo nombre empieza igual que uno de la lista, o lo contiene tras el prefijo de un servidor MCP
- **THEN** la petición SHALL llegar sin esa declaración

#### Scenario: El adaptador no contesta por el proxy
- **WHEN** el CLI pilotado pide permiso para una herramienta de la lista
- **THEN** el adaptador SHALL esperar la decisión del proxy
- **AND** NO SHALL permitirla por su cuenta
