# permission-rules — delta

## ADDED Requirements

### Requirement: Una herramienta interna del agente no pregunta

Una petición que el adaptador de la sesión declara como herramienta interna del
agente SHALL concederse sin escalar en toda sesión cuyo modo no sea manual, y el
registro SHALL anotar la decisión con una procedencia propia, distinta de la de una
regla, de un modo y de la lectura contenida.

El daemon SHALL honrar esa declaración solo cuando la sesión la pilota un adaptador
que viaja con Meltemi, y solo si la petición no trae comando ni ruta alguna. WHERE
la declaración venga de cualquier otro agente, o la petición traiga un comando o
una ruta, SHALL decidirse como si no la llevara. Un `deny` escrito que la alcance
SHALL prevalecer. WHERE la configuración del usuario o la del proyecto pida que las
herramientas internas pregunten, SHALL escalar. WHILE la sesión corre en modo
manual, la petición SHALL escalar y SHALL decir que es una herramienta interna.

El daemon NO SHALL conocer el nombre de ninguna herramienta de ningún proveedor, y
NO SHALL conceder por esta vía una petición sin opción de rechazo.

#### Scenario: Una herramienta interna pasa sin preguntar y deja rastro
- **WHEN** el adaptador propio declara interna una petición sin comando ni ruta, en una sesión sin modo
- **THEN** el daemon SHALL concederla sin escalar
- **AND** el evento de decisión SHALL decir que pasó por ser interna

#### Scenario: Manual pregunta también por una herramienta interna
- **WHEN** la misma petición llega a una sesión en modo manual
- **THEN** SHALL escalar a una persona
- **AND** la petición pendiente SHALL decir que es una herramienta interna

#### Scenario: Un agente no se declara interno a sí mismo
- **WHEN** un agente que no pilota un adaptador de Meltemi marca su petición como interna
- **THEN** SHALL escalar a una persona, en todos los modos

#### Scenario: Una interna que trae un comando es un comando
- **WHEN** una petición declarada interna trae un comando o nombra una ruta
- **THEN** el daemon SHALL decidirla como ese comando o esa ruta
- **AND** NO SHALL concederla por ser interna

#### Scenario: Un deny escrito alcanza a la herramienta interna
- **WHERE** una regla del usuario deniega todas las herramientas sin clase
- **WHEN** llega una petición declarada interna
- **THEN** el daemon SHALL denegar

#### Scenario: Pedir que las internas pregunten devuelve la pregunta
- **WHERE** la configuración del proyecto pide que las herramientas internas pregunten
- **WHEN** llega una petición declarada interna a una sesión en modo autónomo
- **THEN** SHALL escalar a una persona

## MODIFIED Requirements

### Requirement: Motor de reglas y precedencia
El daemon SHALL evaluar cada petición de permiso contra las reglas vigentes
antes de escalarla al humano: efecto `allow` o `deny` por herramienta, prefijo de
comando y prefijo de ruta, con ámbitos de sesión, de proyecto y globales. Entre
las reglas escritas en archivo la precedencia MUST ser: reglas de proyecto sobre
globales, y `deny` sobre `allow` en empate. Una regla de sesión SHALL conceder
solo lo que las reglas escritas no deniegan. Sin regla aplicable, y sin modo,
herramienta interna ni lectura contenida que la resuelva, la petición SHALL escalar
al humano (`ask`). Una regla MUST NOT conceder nada distinto de las opciones que el
agente ofreció.

#### Scenario: Regla permite sin escalar
- **WHEN** llega una petición cuyo comando coincide con una regla `allow` del proyecto
- **THEN** el daemon SHALL responder al agente con la opción de permitir
- **AND** SHALL NOT escalar la petición al cliente

#### Scenario: Deny gana el empate
- **WHERE** una petición coincide con una regla `allow` global y una `deny` de proyecto
- **THEN** el daemon SHALL denegar

#### Scenario: Sin regla se pregunta
- **WHEN** ninguna regla aplica a la petición
- **THEN** el daemon SHALL escalarla como pendiente al humano

#### Scenario: Una regla de sesión no pisa un deny escrito
- **WHERE** el proyecto deniega `git push` y la sesión tiene una regla que permite `git`
- **WHEN** el agente pide ejecutar `git push origin main`
- **THEN** el daemon SHALL denegar

### Requirement: Modos de autonomía como posturas por sesión

Una sesión SHALL poder declarar un modo de autonomía, y el daemon SHALL
componerlo con las reglas del usuario en el punto único de evaluación, en este
orden y sin excepción:

1. Un `deny` del usuario SHALL prevalecer sobre cualquier modo.
2. **Manual** SHALL convertir en pregunta todo lo demás, incluido lo que las
   reglas concederían y las herramientas internas del agente.
3. Una regla `allow` del usuario SHALL conceder en los modos **semi** y
   **autónomo** lo mismo que concede sin modo: la persona aprobó de forma
   explícita lo que la regla nombra.
4. Sin regla que la conceda, toda operación fuera del árbol, de efecto
   irreversible o de clase desconocida SHALL escalar a una persona **en todos los
   modos**, incluido el autónomo (constitución §3).
5. Lo demás SHALL resolverlo el modo, por lista: **semi** SHALL conceder la
   lectura, la búsqueda y la edición contenidas en el árbol de la sesión;
   **autónomo** SHALL conceder además borrar y mover contenidos en el árbol
   cuando la sesión tiene punto de restauración.

WHERE la contención no pueda afirmarse —ruta ausente, sin resolver o fuera del
árbol— la petición SHALL escalar.

Sin modo declarado SHALL regir el usuario con sus reglas, las herramientas internas
del agente y la lectura contenida, sin composición alguna.

NO SHALL existir modo alguno que omita el proxy de permisos, conceda opciones
que el agente no ofreció, o altere la denegación constitucional sin clientes.

#### Scenario: El deny del usuario sobrevive a cualquier modo

- **WHERE** una regla del usuario deniega una petición
- **WHEN** la sesión corre en modo autónomo
- **THEN** la petición SHALL denegarse igualmente

#### Scenario: Lo irreversible escala aunque el modo sea autónomo

- **WHEN** una petición sin regla ejecuta un comando o sale a la red en modo autónomo
- **THEN** SHALL escalar a una persona

#### Scenario: Una regla del usuario concede también en semi y en autónomo

- **WHERE** una regla del usuario permite un comando
- **WHEN** el agente lo pide en modo semi o autónomo
- **THEN** SHALL concederse sin preguntar, con procedencia de regla

#### Scenario: Fuera del árbol pregunta también en autónomo

- **WHEN** una edición fuera del árbol, o con una ruta que sale de él por `..` o por un enlace, llega en modo autónomo
- **THEN** SHALL escalar a una persona

#### Scenario: Una herramienta desconocida pregunta también en autónomo

- **WHEN** llega en modo autónomo una herramienta sin clase conocida y sin regla, que ningún adaptador propio declara interna
- **THEN** SHALL escalar a una persona

#### Scenario: Manual retira lo que las reglas concederían

- **WHERE** una regla del usuario concede una petición
- **WHEN** la sesión corre en modo manual
- **THEN** la petición SHALL escalar a una persona

#### Scenario: Semi concede solo lo contenido

- **WHEN** una edición dentro del árbol de la sesión llega en modo semi
- **THEN** SHALL concederse
- **AND** una edición cuya contención no pueda afirmarse SHALL escalar

#### Scenario: Autónomo borra solo lo que se puede restaurar

- **WHEN** llega en modo autónomo el borrado de un archivo del árbol
- **THEN** SHALL concederse si la sesión tiene punto de restauración
- **AND** SHALL escalar si no lo tiene

#### Scenario: Sin modo, la resolución es la de siempre

- **WHEN** una sesión no declara modo
- **THEN** la resolución SHALL ser la de las reglas del usuario, las herramientas internas y la lectura contenida, sin composición

#### Scenario: Ningún modo omite el proxy

- **WHEN** se recorren los modos admitidos
- **THEN** ninguno SHALL omitir el proxy de permisos
- **AND** ninguno SHALL alterar la denegación sin clientes
