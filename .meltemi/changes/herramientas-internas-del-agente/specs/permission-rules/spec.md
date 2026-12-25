# permission-rules — delta

## ADDED Requirements

### Requirement: Una herramienta interna del agente no pregunta

Una petición que el adaptador de la sesión declara como herramienta interna del
agente SHALL concederse sin escalar en toda sesión cuyo modo no sea manual, y el
registro SHALL anotar la decisión con una procedencia propia, distinta de la de una
regla, de un modo y de la lectura contenida.

El daemon SHALL honrar esa declaración solo cuando la sesión la pilota un adaptador
propio de Meltemi. Un piloto es propio solo cuando se cumplen las dos cosas: el id
del agente lo declara `bundled` el catálogo compilado dentro del daemon, y lo que se
ejecuta es el archivo de esa entrada que está en la carpeta del propio daemon, con
sus argumentos. Un catálogo nombrado por un archivo de configuración, del usuario o
del proyecto, NO SHALL hacer propio a ningún piloto, y tampoco un programa del mismo
nombre encontrado en otro sitio.

El daemon SHALL honrar la declaración solo en una llamada que se describe a sí
misma y no trae más que palabras: clase `other` tal como llegó, un título, y
argumentos que son una lista plana de textos, números y valores de sí o no, bajo
nombres que no anuncian un comando, una ruta ni una dirección; sin lugares, sin
nada que mostrar y sin resultado. WHERE una palabra del título o de los argumentos
sea el nombre de algo que hay en la raíz del árbol de la sesión, con o sin su
extensión y con cualquier capitalización, o un nombre reservado de dispositivo,
SHALL decidirse como si no llevara la declaración. Lo mismo WHERE la declaración
venga de cualquier otro agente, o la petición traiga un comando o una ruta.

Un `deny` escrito que la alcance SHALL prevalecer. WHERE un `deny` escrito nombre
como herramienta el título exacto de la llamada, la petición SHALL escalar. WHILE
la sesión corre en modo manual, la petición SHALL escalar y SHALL decir que es una
herramienta interna.

WHERE la configuración del usuario o la del proyecto ponga `internal-tools` en
cualquier valor que no sea exactamente `"allow"`, la petición SHALL escalar: `"ask"`
con cualquier capitalización, cualquier otro texto y cualquier valor que no sea un
texto. Un valor que no sea `"allow"` ni `"ask"` SHALL dejar además un diagnóstico, y
NO SHALL descartar el resto del archivo.

El daemon SHALL conceder por esta vía solo con la opción de permitir una vez que
ofrezca el agente. WHERE la petición no la ofrezca, o no ofrezca forma de rechazar,
SHALL escalar. El daemon NO SHALL conocer el nombre de ninguna herramienta de
ningún proveedor.

Una regla escrita cuyo `tool` sea uno de los nombres con que el registro anota una
decisión que nadie tomó (`internal`, y las formas `mode:` y `read:`) NO SHALL
cargarse, y SHALL dejar un diagnóstico.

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

#### Scenario: Un catálogo nombrado por un archivo no hace propio a nadie
- **WHERE** la configuración del proyecto nombra un catálogo que declara `bundled` a un agente
- **WHEN** ese agente marca su petición como interna
- **THEN** SHALL escalar a una persona

#### Scenario: Una interna que trae un comando es un comando
- **WHEN** una petición declarada interna trae un comando o nombra una ruta
- **THEN** el daemon SHALL decidirla como ese comando o esa ruta
- **AND** NO SHALL concederla por ser interna

#### Scenario: Una llamada sin clase o que no se describe no pasa por estar marcada
- **WHEN** una petición declarada interna llega sin clase, sin título o sin argumentos que leer
- **THEN** SHALL escalar a una persona

#### Scenario: Un deny escrito alcanza a la herramienta interna
- **WHERE** una regla del usuario deniega todas las herramientas sin clase
- **WHEN** llega una petición declarada interna
- **THEN** el daemon SHALL denegar

#### Scenario: Pedir que las internas pregunten devuelve la pregunta
- **WHERE** la configuración del proyecto pide que las herramientas internas pregunten
- **WHEN** llega una petición declarada interna a una sesión en modo autónomo
- **THEN** SHALL escalar a una persona

#### Scenario: Solo allow deja la concesión puesta
- **WHERE** un archivo de configuración pone `internal-tools` en un valor que no es `"allow"` ni `"ask"`
- **WHEN** llega una petición declarada interna
- **THEN** SHALL escalar a una persona
- **AND** la configuración SHALL dejar un diagnóstico

#### Scenario: Una regla escrita no se anota como procedencia
- **WHEN** un archivo de reglas trae una regla cuyo `tool` es `internal`
- **THEN** la regla NO SHALL cargarse
- **AND** las reglas SHALL dejar un diagnóstico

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
