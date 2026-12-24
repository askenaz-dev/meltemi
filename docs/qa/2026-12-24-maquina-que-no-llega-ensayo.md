<!-- SPDX-License-Identifier: Apache-2.0 -->
# Ensayo del flujo que relanza — maquina-que-no-llega (2026-12-24)

El flujo `Retry` llegó a `main` con el merge `be7e473`. Esta nota cubre la tarea 4.2: el
ensayo a mano de design D10 sobre una ejecución real. La 4.3, la primera vez que ocurra
de verdad, sigue abierta.

## Lo que se hizo

Se lanzó `Retry` a mano desde `main` con el número del CI del 2026-12-23 sobre
`6ddc161`: la ejecución cuyo trabajo `test (macos-latest)` no tuvo máquina en cuatro
intentos. Lanzado a mano, el flujo solo dice qué haría.

## Lo que dijo

Del registro de su propia ejecución en GitHub:

```
Examined run … of .github/workflows/ci.yml: attempt 4 of at most 11, on 6ddc161….
No runner took "test (macos-latest)".
Report only: its failed jobs would be re-run after 45 minutes. Nothing was re-run.
```

El resumen de la ejecución añade lo que GitHub dijo del trabajo. El registro no lo
lleva, a propósito.

## Lo que esto comprueba

- El token del flujo, con los permisos que el flujo pide, puede leer una ejecución, sus
  trabajos y las anotaciones de un trabajo.
- La regla reconoce el caso real: un trabajo cancelado sin pasos y sin máquina, con la
  anotación de GitHub, y todos los demás en verde.
- El cupo se cuenta por intento: era el cuarto, y la espera que toca es de 45 minutos.
- Un lanzamiento a mano no relanza: la ejecución examinada quedó como estaba.

## Lo que pasó con las ejecuciones siguientes

- El CI del propio merge esperó cinco minutos por su máquina de macOS, la recibió y
  terminó en verde. `Retry` arrancó por ese final y quedó omitido, como debe ante una
  ejecución que pasó.

## Lo que sigue sin comprobarse

- Que el token pueda **relanzar**. Un ensayo no relanza.
- Que la publicación arranque sola tras un relanzamiento hecho por el flujo (design D8).
- Las esperas, los relanzamientos seguidos y el agotamiento del cupo, fuera de las
  pruebas con un GitHub simulado.
