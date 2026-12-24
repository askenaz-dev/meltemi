<!-- SPDX-License-Identifier: Apache-2.0 -->
# El primer caso real — maquina-que-no-llega (2026-12-24)

Cubre la tarea 4.3. El mismo día en que el flujo `Retry` llegó a `main`, GitHub volvió a
quedarse corto de máquinas de macOS y el flujo hizo, sin nadie delante, lo que el día
anterior había hecho una persona. Todo lo de esta nota se leyó de GitHub: de los
intentos de cada ejecución y del registro de cada ejecución de `Retry`.

## Lo que pasó

Dos merges seguidos a `main`: `be7e473`, que trae el propio flujo, y `b7041f9`, las
superficies de `modo-sin-preguntas`. Horas en UTC.

**El CI de `b7041f9`.** Su trabajo `test (macos-latest)` no tuvo máquina.

| Intento | De | A | Final | Lo que hizo `Retry` |
| --- | --- | --- | --- | --- |
| 1 | 12:34 | 12:49 | sin máquina | relanzó enseguida |
| 2 | 12:49 | 13:04 | sin máquina | relanzó enseguida |
| 3 | 13:05 | 13:20 | sin máquina | relanzó enseguida |
| 4 | 13:20 | 13:35 | sin máquina | esperó 45 minutos y relanzó |
| 5 | 14:20 | 14:36 | verde | nada: quedó omitido |

**El build de `b7041f9`.** Perdió su trabajo de macOS una vez. `Retry` lo relanzó y el
segundo intento terminó en verde.

**La publicación de `be7e473`.** Pasó sus gates en las tres plataformas y perdió el
trabajo `GUI installers (macos-latest)`.

| Intento | De | A | Final | Lo que hizo `Retry` |
| --- | --- | --- | --- | --- |
| 1 | 12:33 | 13:26 | sin máquina para el instalador | relanzó enseguida |
| 2 | 13:26 | 13:42 | sin máquina | relanzó enseguida |
| 3 | 13:42 | 13:57 | sin máquina | relanzó enseguida |
| 4 | 13:57 | 14:12 | sin máquina | esperó 45 minutos y relanzó |
| 5 | 14:58 | 15:21 | verde | nada |

La versión reservada se conservó en los cinco intentos. Se publicó como `v0.2.62` a las
15:20, con sus catorce archivos, dos horas y cuarenta y siete minutos después de que su
CI terminara en verde. Nadie relanzó nada a mano.

**La publicación de `b7041f9`.** Arrancó sola a las 14:36, dos segundos después de que
el quinto intento de su CI terminara en verde.

## Lo que esto comprueba

- **El token del flujo puede relanzar.** Lo hizo diez veces, sobre CI, Build y Release,
  con el permiso que el flujo pide.
- **La publicación sigue al relanzamiento que termina en verde.** El quinto intento del
  CI lo había lanzado `Retry`, y al terminar GitHub emitió el evento que arranca
  Release. Era lo que el design D8 dejaba sin saber, y con ello el escenario «La
  publicación sigue al relanzamiento que termina en verde» queda verificado.
- **Las esperas son las de la lista.** Tres relanzamientos seguidos y, tras el cuarto
  intento, 45 minutos.
- **Solo se relanza lo que no arrancó.** Cada examen nombró un único trabajo, el de
  macOS, con todos los demás en verde u omitidos.
- **Release termina la misma versión** cuando se relanza, como dice
  `release-automatica-main` D4.

## Lo que se vio y no se esperaba

- Cada intento fallido del CI arranca una ejecución de Release, que espera su turno
  detrás de la que esté en curso y luego se omite. Y cada una de esas, al omitirse,
  arranca una de `Retry` que se omite también. Es ruido en la lista de ejecuciones y
  nada más.
- `v0.2.61` no existe: era la versión de `6ddc161`, cuyo CI del 2026-12-23 nunca tuvo
  máquina. Su contenido salió en `v0.2.62`.

## Lo que sigue sin verse

- El cupo agotado, fuera de las pruebas con un GitHub simulado.
- Un Build antiguo que no se relanza porque `main` avanzó.
- Si los relanzamientos generan correos.
