# Tasks — barra-de-trabajo

Un commit atómico por tarea, con referencia `(barra-de-trabajo N.M)` y sin trailers de
co-autoría. Cada grupo se puede fusionar y publicar por separado. El grupo 3 depende de
`conversacion-que-continua`.

## 1. Una sola franja

- [ ] 1.1 `DesktopMenu.svelte` absorbe la búsqueda de la paleta y el indicador de
  permisos; `TopBar.svelte` se retira; cada vista sin sesión lleva su título dentro
  (design D1); pruebas de que toda vista sigue teniendo título accesible
- [ ] 1.2 «Nueva conversación» en lo alto de la barra lateral, con su acorde y su forma
  plegada; sale de la franja (D2)
- [ ] 1.3 Prueba que mide la distancia de la conversación al borde en una sesión con
  avisos activos: menos de 120 px con la densidad estándar (D1)
- [ ] 1.4 El menú en macOS: comprobar qué queda en la barra del sistema y qué en la
  franja

## 2. El riel y el árbol

- [ ] 2.1 El riel de destinos al pie, con su forma vertical al plegar; el Compositor y
  el Editor salen de la lista (D3); pruebas de teclado y de nombres accesibles
- [ ] 2.2 Retirar el separador de reparto (`nav-split.ts`) y leer sin error un estado
  guardado que lo trae (D3)
- [ ] 2.3 El árbol a todo el alto, con el patrón `treegrid`: flechas, Inicio, Fin y
  nivel anunciado (D4); prueba con lector de pantalla
- [ ] 2.4 Retirar la sección «Abiertas»; la marca de abierta en la fila (D5)
- [ ] 2.5 «Método» y «Conversaciones»: nombres, visibilidad en el riel y la entrada de
  la paleta (D6); catálogo en español e inglés

## 3. Las filas

- [ ] 3.1 La fila de dos líneas con estado, título, agente, configuración y edad o lo
  que espera; marcas de abierta, laterales y sin preguntas (D4)
- [ ] 3.2 El orden por señal sin cabeceras y el grupo «En pausa» plegado a cinco, con
  «Ver todas» (D4); corrige las pruebas de las cubetas
- [ ] 3.3 La fila del proyecto: rama, cuenta de lo que espera y «Nueva conversación
  aquí»; estados vacíos (D4)
- [ ] 3.4 Densidad compacta y ancho mínimo: nada se recorta ni se anima

## 4. Sin carpeta

- [ ] 4.1 `project/relocate` en `proto/` y en el daemon, con casos de conformidad y
  pruebas de los rehúsos; los registros no se reescriben (D7)
- [ ] 4.2 `meltemi projects relocate` y la entrada de la paleta de la TUI (D7)
- [ ] 4.3 El grupo «Sin carpeta» con «Reubicar…» y «Olvidar», y su confirmación (D7)

## 5. Cierre

- [ ] 5.1 TUI: los dos nombres de vista (D9)
- [ ] 5.2 Android: la lista «Conversaciones» con la fila de dos líneas y el orden por
  señal (D9); escenario en `npm run test:mobile-ui`
- [ ] 5.3 `desktop/tests/scenarios_shell.rs`: las tres zonas nuevas y lo retirado
- [ ] 5.4 Escenario de navegador a 900, 1280 y 1600 px, en claro y en oscuro, con
  movimiento reducido
- [ ] 5.5 `docs/ux/design-system.md` («Shell architecture»), la guía del escritorio y
  sus pares en inglés; capturas nuevas
- [ ] 5.6 `docs/plan-de-cambios.md` y archivo del cambio
