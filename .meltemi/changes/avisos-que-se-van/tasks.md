# Tasks — avisos-que-se-van

Un commit atómico por tarea, con referencia `(avisos-que-se-van N.M)` y sin trailers
de co-autoría. Cada grupo se puede fusionar y publicar por separado.

## 1. Avisos que flotan y se van

- [x] 1.1 `notices.ts`: todo aviso tiene vida, con la clase y la sesión como clave de
  renovación; la confirmación conserva sus 6 s; la pausa alcanza a todos los visibles
  (design D1, D2, D5), con pruebas unitarias de cada plazo
- [x] 1.2 `Notices.svelte` sale del flujo: región flotante en la esquina elegida, por
  encima del compositor, tres visibles y el contador (D3); prueba de que nada cambia
  de posición y de que no cubre el compositor ni un permiso en espera
- [x] 1.3 La bandeja de avisos en la barra de estado: tope de 50, vistos y no vistos,
  «Ir» y «Vaciar los vistos» (D4), con pruebas
- [x] 1.4 Un aviso por sesión cuando no está a la vista y ninguno cuando lo está (D5);
  corrige la prueba que hoy exige que un permiso no deje aviso nunca
- [x] 1.5 Revisar cada sitio que empuja un aviso (la tabla del informe de exploración
  tiene 60): clase correcta, y los errores de formulario junto a su campo
- [x] 1.6 Catálogo de mensajes en español e inglés

## 2. Ajustes y versión nueva

- [x] 2.1 `UiState` gana esquina, vida, medio y clases, guardados en
  `desktop-ui.json` (`desktop/src/uistate.rs`), con valores por defecto y lectura de
  un archivo anterior (D2, D3, D6)
- [x] 2.2 Ajustes › Avisos con sus controles y «Probar aviso»; dice el bloqueo del
  sistema con su remedio (`noticesBlocked`, que hoy nadie muestra)
- [x] 2.3 `UpdateNotice.svelte` entra en la región de avisos; irse solo cuenta como
  «Más tarde» (D8), con prueba

## 3. La ventana emergente

- [ ] 3.1 **Medir antes de prometer**: una ventana de Tauri que no toma el foco, queda
  encima y fuera de la barra de tareas, en Windows, macOS y Linux (X11 y Wayland), y
  el área de trabajo del monitor. Nota en `docs/research/` con lo que cada plataforma
  permite
  - Sin marcar: la nota está en `docs/research/ventana-emergente-de-avisos.md` con
    Windows medido el 2026-12-24. macOS y Linux están leídos en el código de Tauri y
    no medidos: hace falta una máquina de cada uno.
- [ ] 3.2 La ventana emergente: una sola, hasta tres avisos, vida y pausa, cierre al
  volver el foco (D6); permisos de `desktop/capabilities/` al mínimo
  - Sin marcar: hecha y medida en Windows, donde no toma el foco, queda encima y no
    sale en la barra de tareas. Falta medirla en macOS y en Linux, y que una persona
    pase el puntero por ella y vuelva a Meltemi para ver la pausa y el cierre.
- [ ] 3.3 Colocación por esquina y por monitor, con escalas de 100 %, 150 % y 200 %
  - Sin marcar: `popup::origin` tiene pruebas a 100 %, 150 % y 200 % y con un monitor
    que no es el primero. Medida en Windows a 250 % en un solo monitor, en las dos
    esquinas. Falta medirla a las otras escalas y con un segundo monitor.
- [ ] 3.4 La salida a la notificación del sistema donde no se puede colocar, y el
  ajuste que la elige; el texto de fuera no lleva título ni instrucción
  - Sin marcar: el ajuste elige el medio, el texto de fuera nombra al agente y al
    proyecto, y `popup::can_place` manda a la notificación del sistema en Wayland.
    Esa salida tiene pruebas y nadie la ejecutó en un escritorio Wayland.
- [ ] 3.5 No mostrarla cuando el sistema declara presentación, pantalla completa u
  horas de silencio, donde 3.1 diga que se puede leer
  - Sin hacer: en Windows se puede leer, pero pide la crate `windows` como
    dependencia directa o una declaración `unsafe`, y el diseño no nombra ninguna.
    En macOS y en Linux no se midió. Necesita una decisión del mantenedor.

## 4. Ir a lo que espera

- [x] 4.1 El turno terminado como momento que avisa (`attention.ts`, `stores.ts`), con
  su regla de transición y su interruptor (D5)
- [ ] 4.2 Activar un aviso, de dentro o de fuera, abre la sesión con el foco en la
  pregunta (D7); prueba con la ventana minimizada
  - Sin marcar: hecho de dentro y de fuera. La prueba con la ventana minimizada
    necesita que una persona pulse la ventana emergente: Windows solo deja pasar al
    frente a quien recibió la última entrada del usuario.

## 5. Terminal y teléfono

- [x] 5.1 TUI: la línea de alerta caduca, la lista se acota a 50 y cuenta los no
  vistos; `[notices] life-seconds` (D10), con pruebas
- [x] 5.2 Android: la región de avisos bajo la cabecera sustituye a la línea `said`;
  los vencimientos se ven; la vida en los ajustes del compañero (D10); escenario en
  `npm run test:mobile-ui`

## 6. Cierre

- [x] 6.1 Escenario de navegador: un error se va a los 10 s y queda en la bandeja;
  doce permisos fuera de la vista son un aviso; el aviso no cubre el compositor
- [ ] 6.2 Recorrido con teclado y con lector de pantalla en Windows y macOS
  - Sin hacer: necesita una persona con un lector de pantalla, y una máquina con macOS.
- [x] 6.3 `docs/ux/design-system.md` («Signal priority», «Elevation and density»),
  `docs/faq.md`, la guía del escritorio y sus pares en inglés
- [ ] 6.4 Prueba con una sesión real en segundo plano y nota en `docs/qa/`
  - Sin hacer: necesita un agente real y una persona delante.
- [ ] 6.5 `docs/plan-de-cambios.md` y archivo del cambio
  - Sin hacer: es del cierre del cambio, cuando las tareas abiertas estén resueltas.
