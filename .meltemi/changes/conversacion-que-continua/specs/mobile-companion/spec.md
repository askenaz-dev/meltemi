# mobile-companion — delta

## ADDED Requirements

### Requirement: El teléfono lee la conversación como un hilo

El compañero SHALL listar una entrada por conversación, con la pausa dicha con glifo y
palabra, y SHALL mostrar el hilo de todos sus tramos con un separador en cada pausa
que diga desde cuándo, por qué y cómo continuó. Un fallo SHALL decirse con palabras
elegidas por la clase y la fase registradas, con el texto del agente a un toque. Una
instrucción que no salió SHALL decirse como no enviada.

#### Scenario: Una conversación en pausa no se lee como terminada en el teléfono
- **WHEN** el tramo de una conversación termina por inactividad
- **THEN** su fila SHALL decir «en pausa» con su glifo
- **AND** NO SHALL decir «finalizada»

#### Scenario: El hilo del teléfono muestra las pausas
- **WHEN** se abre en el teléfono una conversación de dos tramos
- **THEN** SHALL verse el historial de ambos con un separador entre ellos

### Requirement: Dirigir alcanza a una conversación en pausa

El compañero SHALL ofrecer el campo de instrucción también ante una conversación en
pausa, y SHALL decir antes de enviar qué hará la instrucción: retomar, reintentar o
continuar con un informe. Enviar SHALL continuar la conversación en el equipo por el
mismo verbo que dirige una sesión viva, pidiendo desacople. WHERE la continuación es
con informe, el compañero SHALL permitir leerlo y enviar sin él, y NO SHALL permitir
editarlo. El compañero SHALL permitir reenviar una instrucción que no salió. NO SHALL
ofrecer abrir una conversación nueva. Los controles SHALL medir al menos 48 píxeles de
alto y separarse al menos 8. Elegir una autonomía más alta al continuar SHALL pedir
confirmación.

#### Scenario: Retomar desde el teléfono
- **WHEN** la persona envía una instrucción a una conversación en pausa cuyo agente retoma
- **THEN** la conversación SHALL continuar en el equipo
- **AND** el teléfono SHALL mostrar la respuesta en el mismo hilo, sin esperar a que el turno termine para liberar el campo

#### Scenario: El teléfono dice qué va a pasar
- **WHEN** se abre en el teléfono una conversación cuyo agente no anuncia carga
- **THEN** bajo el campo SHALL decirse que el agente empezará de nuevo con un informe
- **AND** SHALL ofrecerse leer el informe

#### Scenario: El informe no se edita en el teléfono
- **WHEN** la persona abre el informe en el teléfono
- **THEN** SHALL poder leerlo y enviar con él o sin él
- **AND** NO SHALL ofrecerse un campo para cambiarlo

#### Scenario: El teléfono no abre conversaciones
- **WHEN** se recorre el compañero con una conversación en pausa abierta
- **THEN** ninguna acción SHALL crear una conversación que no existía
