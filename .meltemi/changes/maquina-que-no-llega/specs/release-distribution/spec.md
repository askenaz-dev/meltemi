# release-distribution — delta

## ADDED Requirements

### Requirement: Un trabajo que ninguna máquina tomó se relanza solo, con límite
WHEN una ejecución de un flujo del repositorio sobre la rama principal termina
fallida y la única causa es que ninguna máquina tomó alguno de sus trabajos, el
pipeline SHALL relanzar los trabajos fallidos de esa misma ejecución, sobre el
mismo commit y sin cambiar lo que ejecuta. Un trabajo SHALL contar como no
tomado solo si no ejecutó ningún paso, no tiene máquina asignada y la
plataforma lo declara en las anotaciones del propio trabajo; ante cualquier
duda el pipeline MUST NOT relanzar. El pipeline MUST NOT relanzar un trabajo
que ejecutó algún paso: SHALL relanzar una ejecución solo si todo otro trabajo
suyo terminó con éxito o fue omitido. MUST NOT relanzar una ejecución
cancelada, ni una ejecución de otra rama o de otro repositorio. WHERE relanzar
una ejecución cancelaría otra más nueva de su misma rama, el pipeline SHALL
relanzarla solo mientras su commit siga siendo la punta de la rama principal.
Los relanzamientos SHALL tener un máximo y unas esperas declarados
en el propio pipeline, y los relanzamientos hechos por una persona SHALL contar
en ese máximo. Cada decisión SHALL quedar escrita en la ejecución que la tomó,
con la ejecución examinada, el intento, los trabajos sin máquina y la razón.
IF el máximo se agota, THEN el pipeline SHALL fallar nombrando la ejecución y
declarando que la publicación de ese commit espera. El relanzamiento MUST NOT
abrir un camino nuevo a publicar: MUST NOT lanzar un flujo que no existiera,
MUST NOT leer secretos y MUST NOT correr en un entorno de publicación o de
firma.

#### Scenario: Un trabajo sin máquina se relanza
- **WHEN** el CI de un push a la rama principal termina fallido y su único trabajo no exitoso no ejecutó ningún paso, no tiene máquina y lleva la anotación de la plataforma que lo declara no tomado
- **THEN** el pipeline SHALL relanzar los trabajos fallidos de esa ejecución
- **AND** el relanzamiento SHALL correr sobre el mismo commit

#### Scenario: Un trabajo que ejecutó un paso no se relanza
- **IF** el trabajo no exitoso ejecutó al menos un paso
- **THEN** el pipeline SHALL NOT relanzar la ejecución
- **AND** SHALL dejar escrita la razón

#### Scenario: Un fallo real junto a un trabajo sin máquina no se relanza
- **IF** en la misma ejecución un trabajo no fue tomado y otro no terminó con éxito ni fue omitido
- **THEN** el pipeline SHALL NOT relanzar la ejecución
- **AND** SHALL nombrar el trabajo que no pasó

#### Scenario: Un build que ya no es el último no se relanza
- **IF** la ejecución es de un flujo que cancela la ejecución en curso de su rama y su commit ya no es la punta de la rama principal
- **THEN** el pipeline SHALL NOT relanzarla

#### Scenario: Una ejecución cancelada no se relanza
- **IF** la ejecución terminó cancelada, por una persona o por una ejecución más nueva
- **THEN** el pipeline SHALL NOT relanzarla

#### Scenario: Sin la declaración de la plataforma no se relanza
- **IF** un trabajo no ejecutó pasos ni tiene máquina, pero ninguna anotación suya lo declara no tomado
- **THEN** el pipeline SHALL NOT relanzar la ejecución

#### Scenario: Otra rama u otro repositorio no se relanzan
- **IF** la ejecución no es de la rama principal o procede de un fork
- **THEN** el pipeline SHALL NOT relanzarla

#### Scenario: El máximo agotado se declara
- **IF** la ejecución ya gastó el máximo de relanzamientos declarado
- **THEN** el pipeline SHALL NOT relanzarla
- **AND** SHALL fallar nombrando la ejecución y declarando que la publicación de ese commit espera

#### Scenario: Un relanzamiento hecho por una persona cuenta
- **WHEN** una persona relanzó la ejecución entre dos intentos automáticos
- **THEN** ese relanzamiento SHALL contar en el máximo

#### Scenario: Si alguien ya la relanzó no se relanza otra vez
- **IF** al terminar la espera la ejecución ya no está terminada o su intento cambió
- **THEN** el pipeline SHALL NOT relanzarla

#### Scenario: La publicación sigue al relanzamiento que termina en verde
- **WHEN** el CI relanzado de un push a la rama principal termina con éxito
- **THEN** la publicación de ese commit SHALL correr con los mismos controles que tras un primer intento con éxito
- **AND** SHALL reservar o reutilizar una sola versión para ese commit

#### Scenario: Cada decisión queda escrita
- **WHEN** el pipeline examina una ejecución fallida de la rama principal
- **THEN** SHALL dejar escrito cuál examinó, qué intento era, qué trabajos no tuvieron máquina y qué decidió

#### Scenario: El ensayo no relanza
- **WHEN** una persona lanza el examen a mano sobre una ejecución
- **THEN** el pipeline SHALL escribir qué haría
- **AND** SHALL NOT relanzar nada
- **AND** SHALL relanzar solo cuando se le pide de forma expresa, nunca por omisión

## MODIFIED Requirements

### Requirement: Controles estructurales del camino sin paso humano
WHILE la publicación de una release no exija la intervención de una persona, el
repositorio SHALL sostener controles estructurales declarados en código: toda
acción de terceros de los workflows MUST pinearse por commit completo; todo
workflow SHALL declarar permisos mínimos y solo los jobs que publican SHALL
elevar los suyos, con una única excepción: el job que relanza trabajos que
ninguna máquina tomó SHALL poder elevar el permiso de escribir ejecuciones, y
MUST NOT elevar ningún otro permiso de escritura, leer secretos ni correr en un
entorno; los jobs que publican o usan credenciales de publicación SHALL correr
en un entorno restringido a la rama principal; el pipeline MUST rehusar
publicar un commit no alcanzable desde la rama principal, una versión que ya
tenga tag o una versión no mayor que la mayor publicada; los tags de versión
MUST NOT poder moverse ni borrarse; y la rama principal MUST NOT poder
reescribirse ni borrarse.

#### Scenario: Acción sin pinear rechazada
- **IF** un workflow referencia una acción por tag o por rama
- **THEN** la verificación SHALL fallar nombrando el workflow y la acción

#### Scenario: Workflow sin permisos declarados rechazado
- **IF** un workflow no declara sus permisos
- **THEN** la verificación SHALL fallar nombrando el workflow

#### Scenario: Versión ya publicada no se republica
- **IF** la versión del commit ya tiene tag
- **THEN** el pipeline SHALL NOT publicar

#### Scenario: Versión menor no se publica
- **IF** la versión del commit no es mayor que la mayor ya publicada
- **THEN** el pipeline SHALL NOT publicar

#### Scenario: Commit fuera de la rama principal no se publica
- **IF** el commit no es alcanzable desde la rama principal
- **THEN** el pipeline SHALL NOT publicar

#### Scenario: Credenciales solo en el entorno de publicación
- **WHEN** un job usa una credencial de publicación
- **THEN** SHALL correr en el entorno restringido a la rama principal

#### Scenario: El job que relanza solo puede relanzar
- **WHEN** se inspecciona el job que relanza trabajos que ninguna máquina tomó
- **THEN** su único permiso de escritura SHALL ser el de escribir ejecuciones
- **AND** SHALL NOT nombrar ningún secreto ni correr en ningún entorno
- **AND** SHALL NOT lanzar, cancelar ni borrar ninguna ejecución: solo relanzar los trabajos fallidos de la que examina
