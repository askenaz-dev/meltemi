# Design — barra-de-trabajo

Maqueta: `docs/ux/mockups/meltemi-completo.html`, pantalla «Sesión». Continúa la de
diciembre, `docs/ux/mockups/replanteo-sesiones-y-flota.html`.

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿«Nueva conversación» pasa de la franja a lo alto de la barra lateral? | **Sí**. Está junto a la lista donde aparece lo que crea (D2) |
| P2 | ¿Los destinos pasan a un riel al pie y desaparece el reparto ajustable entre navegación y proyectos? | **Sí**. El árbol se queda con todo el alto. Retira un requisito vivo (D3) |
| P3 | ¿Las cuatro cubetas con cabecera pasan a ser filas ordenadas, con «En pausa» como único grupo? | **Sí**. El mismo orden con menos líneas (D4) |
| P4 | ¿Sale la sección «Abiertas» de la barra lateral? | **Sí**. El árbol marca lo abierto y la tira de pestañas sigue ahí. Retira un requisito vivo (D5) |
| P5 | ¿«Proyecto» pasa a llamarse «Método» y solo aparece con `.meltemi/`? | **Sí**, también en la TUI (D6) |
| P6 | ¿La barra superior se funde con el menú en una sola franja? | **Sí**. Es lo que deja la conversación a menos de 120 px del borde (D1) |

## D1 — Una sola franja arriba

Hoy hay dos: el menú con su barra de iconos (`DesktopMenu.svelte`, 34 px) y la barra
superior con título, búsqueda, bandeja de permisos y «Nueva sesión»
(`TopBar.svelte`, 54 px). Quedan en una, de 36 px:

- A la izquierda, el control que pliega la barra lateral y los menús.
- En el centro, la búsqueda de la paleta con su acorde.
- A la derecha, el indicador de permisos, que es la única señal que el design
  system exige siempre visible.

El título y el rastro de la vista desaparecen de la franja: la pestaña y la cabecera
de la sesión ya dicen dónde se está, y las demás vistas llevan su título dentro.
«Nueva sesión» se va a la barra lateral (D2).

**La cuenta.** Franja 36 + tira de pestañas 34 + cabecera de la sesión 44 = 114 px
con la densidad estándar. Los avisos ya no ocupan alto (`avisos-que-se-van`) y la
cabecera vuelve a una fila (`paneles-a-un-gesto`). Con el daemon inalcanzable, el
banner añade su alto: es el estado de la aplicación y va por encima de todo.

El requisito vivo de las tres zonas se conserva: barra lateral, franja superior y
barra de estado. Cambia qué lleva cada una.

## D2 — La barra lateral, de arriba abajo

1. **«Nueva conversación»**: el único botón sólido de la zona, con su acorde
   (Ctrl+N). Plegada la barra, queda su icono.
2. **«Proyectos»** y su «+» para abrir una carpeta.
3. **El árbol**: proyecto → conversaciones. Ocupa todo el alto que queda y se
   desplaza dentro de sí.
4. **El riel de destinos** (D3).
5. **Identidad y Ajustes**, como hoy.

El ancho se sigue ajustando con su borde, y la barra se sigue plegando a su riel:
esos dos requisitos vivos no cambian.

## D3 — Los destinos, en un riel

Cinco destinos en una fila al pie del árbol, cada uno con icono y palabra:
**Conversaciones**, **Método**, **Permisos**, **Flota** y **Uso**. Permisos lleva
su cuenta. Los dígitos 1 a 5 siguen llevando a ellos en ese orden, y la paleta
también.

El Compositor y el Editor dejan de ser destinos de la lista. Al primero lo
sustituye «Nueva conversación»; al segundo se llega abriendo un archivo, como ya
ocurre.

Con esto desaparece el **separador que repartía el alto** entre la lista de destinos
y el árbol (`nav-split.ts`, `Sidebar.svelte:497-512`). No hay dos zonas que
repartir. El requisito «Reparto ajustable entre la navegación y los proyectos» se
retira, y la preferencia guardada se ignora al leer un archivo anterior.

Con la barra plegada, el riel se dibuja en vertical con sus iconos, sus nombres
accesibles y la cuenta de permisos.

**Alternativa descartada**: un riel vertical de iconos a la izquierda de la barra,
como en un editor. Gasta 48 px de ancho siempre, para cinco destinos que se usan
poco frente al árbol.

## D4 — La fila de una conversación

Dos líneas:

- **Primera**: glifo de estado y título. El título se corta con puntos suspensivos.
- **Segunda**: avatar pequeño del agente, la edad o lo que espera, con su palabra
  («espera tu decisión», «lista», «trabajando», «en pausa · hace 2 h»), y el nombre
  de la configuración. La palabra del estado va antes porque es lo que no se puede
  recortar: cuando la fila no da, cede el nombre de la configuración.

A la derecha, las marcas, cada una con forma y nombre accesible: abierta en una
pestaña, cuántos laterales tiene, y si corre sin preguntas.

**El orden.** El de la señal, que ya rige: primero las que esperan una decisión,
luego las listas para una instrucción, luego las que trabajan, luego las que
fallaron y al final las que están en pausa. Una conversación que quedó en pausa por
un fallo lleva `▲` y la palabra «falló» (`conversacion-que-continua` D3) y no entra
en el grupo plegado: tiene un mensaje sin enviar que espera a la persona. Las tres primeras no llevan cabecera: su glifo y su palabra ya dicen
el estado en cada fila. **«En pausa» sí es un grupo**, con su cuenta, plegado a las
cinco más recientes y con «Ver todas», que lleva a Conversaciones.

Un cambio de estado mueve la fila a su sitio sin animación. Nada se mueve bajo el
cursor.

**El proyecto.** Su fila lleva el nombre, la rama cuando es un repositorio, y la
cuenta de las conversaciones que esperan a la persona. Al pasar el puntero o con el
foco, ofrece «Nueva conversación aquí» y un menú.

El árbol sigue el patrón `treegrid` de WAI-ARIA: flechas para recorrer y plegar,
Inicio y Fin, y el nivel anunciado.

## D5 — Sin sección «Abiertas»

La barra tenía una sección propia con las pestañas abiertas
(`Sidebar.svelte:523`). Con el árbol como contenido principal es una lista
repetida: la conversación abierta ya lleva su marca en su fila, y la tira sigue
siendo el sitio donde se ordenan y se cierran las pestañas. El requisito «Las
pestañas abiertas se gobiernan desde la barra» se retira. Cerrar una pestaña sigue
sin terminar la conversación.

## D6 — «Método», y solo donde lo hay

La vista que lista specs y changes se llama «Método» en el escritorio y en la TUI.
En el riel aparece cuando el proyecto activo tiene `.meltemi/`. Sin él, no está en
el riel; la paleta ofrece «Iniciar el método en este proyecto», que lleva a la misma
vista con su estado vacío y su acción. La tecla 2 sigue llevando a ella.

«Sesiones» pasa a llamarse «Conversaciones», que es la unidad que
`conversacion-que-continua` deja.

## D7 — Los proyectos sin carpeta

Van a un grupo al final del árbol, «Sin carpeta · 3», plegado. Cada fila dice la
ruta que falta y ofrece:

- **«Reubicar…»**: elegir la carpeta nueva. El daemon cambia la raíz del proyecto
  conservando sus conversaciones (`project/relocate`). La CLI lo ofrece también.
  El CLI de un agente busca su conversación por carpeta, así que una conversación
  reubicada puede no retomar con su memoria: `conversacion-que-continua` lo trata
  como una carga rehusada y ofrece reintentar o continuar con un informe. La
  confirmación de reubicar lo dice.
- **«Olvidar»**: lo quita del registro, como hoy (`project/forget`). Las
  conversaciones no se borran del disco; dejan de listarse.

Un proyecto sin carpeta no desaparece sin que la persona lo decida, como ya exige la
spec viva.

## D8 — La barra de estado

No cambia de estructura. Gana lo que traen otros cambios: la campana de avisos y la
cuenta de sesiones sin preguntas.

## D9 — El teléfono y el terminal

**Android.** La navegación del compañero no cambia. Su lista de sesiones adopta la
fila de dos líneas y el orden por señal, y el destino se llama «Conversaciones».

**TUI.** Cambian dos nombres de vista: «Conversaciones» y «Método». Las teclas, no.

## Pantallas

**Barra lateral**: «Nueva conversación» · «Proyectos» · árbol · riel · identidad.

**Fila de conversación**: «● Crear tres agentes» / «CC · espera tu decisión ·
Predeterminada».

**Grupo en pausa**: «En pausa · 12» · cinco filas · «Ver todas».

**Sin carpeta**: «Sin carpeta · 3» · «C:\Users\…\prueba-agosto · no existe» ·
«Reubicar…» · «Olvidar».

**Proyecto vacío**: «Este proyecto no tiene conversaciones» · «Nueva conversación
aquí».

**Sin proyectos**: «Abre una carpeta para empezar» · «Abrir carpeta».

## Lo que no se verificó

- La cuenta de 114 px sale de las alturas de la maqueta. Se mide en la aplicación
  real, en las tres plataformas y con las dos densidades.
- Que reubicar pueda conservar el historial sin reescribir los registros de sesión,
  que son apend-only. El diseño supone que basta con cambiar el índice.
- Si un agente retoma una conversación tras mover su carpeta. Lo mide
  `conversacion-que-continua` en su primera tarea.
- El comportamiento del menú en macOS, donde el sistema tiene su propia barra.
- La maqueta se revisó en tema oscuro. Falta el claro.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Quien usa el reparto ajustable lo pierde | El árbol gana más alto del que el reparto podía darle; se dice en las notas de versión |
| Las filas de dos líneas muestran menos conversaciones | La densidad compacta las deja en 36 px; «En pausa» va plegado |
| Sin cabeceras no se distingue un estado de otro | Glifo y palabra en cada fila, y nombre accesible con el estado |
| El riel no cabe en una barra estrecha | Al ancho mínimo quedan los iconos con su nombre accesible; la palabra cede primero |
| Reubicar apunta a la carpeta equivocada | Confirma mostrando la ruta vieja y la nueva; se puede reubicar otra vez |

## Entregas

1. La franja única y «Nueva conversación» en la barra. 2. El riel y el árbol a todo
el alto. 3. Las filas de conversación y su orden. 4. Sin carpeta y reubicar.
5. Nombres en TUI y teléfono, y documentación.
