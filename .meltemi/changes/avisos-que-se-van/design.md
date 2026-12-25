# Design — avisos-que-se-van

Maqueta: `docs/ux/mockups/meltemi-completo.html`, pantallas «Avisos» y «Ajustes de
avisos».

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Se va solo todo aviso, también un error y un vencimiento? | **Sí**. Quedan en la bandeja como «no vistos» hasta que se miran. Deroga «Avisos transitorios y avisos que se quedan» (D1, D4) |
| P2 | Dentro de la ventana, abajo a la derecha es donde se escribe y se decide. ¿Dónde va el aviso? | **Abajo a la derecha, por encima del compositor**, nunca sobre él. Arriba a la derecha como opción (D3) |
| P3 | Fuera de la ventana, ¿ventana emergente de Meltemi o notificación del sistema? | **La de Meltemi por defecto**: es la única que deja elegir esquina y vida. La del sistema queda como opción (D6) |
| P4 | ¿Qué avisa con la ventana en segundo plano? | **Lo que te espera, el turno que termina y la sesión que falla**, cada uno con su interruptor (D5) |
| P5 | ¿Cuánto vive? | **10 s por defecto**; 15, 20 y «hasta que lo cierre» (D2) |
| P6 | ¿Se puede permitir o rechazar desde el aviso? | **No**. Lleva a la conversación, donde se ve lo que se aprueba (D7) |
| P7 | ¿El aviso de versión nueva sigue la misma regla? | **Sí**. Al irse queda en la barra de estado, como hoy con «Más tarde» (D8) |

## D1 — Un aviso flota y se va

Los avisos salen del flujo de la ventana. `Notices.svelte` deja de ser una pila de
barras entre la franja y la vista (`App.svelte:721`) y pasa a ser una región
flotante en una esquina. La vista gana esa altura y nada se desplaza cuando un
aviso llega o se va.

Todo aviso tiene vida. La distinción de hoy entre el tono que caduca (`info`) y los
que no (`warn`, `danger`; `notices.ts:76`) desaparece: el tono dice la
consecuencia con su icono y su palabra, no si se queda.

Se ven tres como máximo. Si hay más, una ficha «+2 más» abre la bandeja.

**Alternativa descartada**: mantener los errores fijos y hacer flotantes solo los
demás. Es justo lo que el mantenedor pide quitar, y un error que nadie cierra
termina tapado por el siguiente.

## D2 — La vida se elige

| Ajuste | Valores | Por defecto |
|---|---|---|
| Vida del aviso | 10 s, 15 s, 20 s, hasta que lo cierre | 10 s |

- Una confirmación de algo que la persona acaba de hacer («Copiado», «Guardado»)
  conserva sus 6 s de hoy. No pide nada y no merece más pantalla.
- El plazo se detiene mientras el puntero o el foco estén sobre **cualquier** aviso
  de la región, y se reinicia al salir. Así nada se mueve bajo la mano.
- «Hasta que lo cierre» existe por accesibilidad: quien lee despacio o con
  ampliación necesita poder quitar el límite (WCAG 2.2.1).
- Los temporizadores siguen viviendo en el módulo y no en el componente, así que
  cambiar de vista no los reinicia (`notices.ts:29-33`).

## D3 — Dónde aparece

| Ajuste | Valores | Por defecto |
|---|---|---|
| Esquina | abajo a la derecha, arriba a la derecha | abajo a la derecha |

Dentro de la ventana, «abajo a la derecha» significa **encima del compositor y de la
barra de estado**. La región se ancla al borde superior del compositor de la sesión
visible, o a la barra de estado cuando la vista no tiene compositor. Se conserva el
requisito vivo de que un aviso flotante no cubra el compositor ni las opciones de un
permiso que espera.

«Arriba a la derecha» queda bajo la franja superior.

El ancho es de 360 px como máximo. En una ventana de menos de 600 px ocupa el ancho
disponible con sus márgenes.

**Alternativa descartada**: la esquina inferior real, sobre el compositor. Taparía
el botón de enviar y las opciones de un permiso, que es por lo que
`UpdateNotice.svelte:81-83` se puso arriba.

## D4 — Lo que se fue queda en la bandeja

La barra de estado gana una campana con el número de avisos no vistos. Abre la
**bandeja de avisos**: los últimos 50 de esta ejecución, del más reciente al más
antiguo, cada uno con su icono y palabra de clase, su texto, su hora relativa y,
cuando nombra algo, «Ir».

- Un aviso pasa a visto al abrir la bandeja o al visitar lo que nombra.
- Un vencimiento, un fallo o un error **no** pasan a visto por irse de la esquina.
  Es lo que conserva la obligación de que no se descarten en silencio.
- «Vaciar» quita los vistos. Lo no visto no se vacía sin verlo.
- La bandeja vive en la memoria del cliente. No se escribe en disco y no la guarda
  el daemon: eso es `visto-y-pendiente`.

No es la bandeja de permisos. Aquella dice qué hay que decidir ahora; esta, qué
pasó.

## D5 — Qué avisa y por dónde

| Clase | Con la sesión a la vista | Ventana al frente, sesión no visible | Ventana en segundo plano |
|---|---|---|---|
| Te espera: permiso, pregunta o compuerta | nada: la pregunta ya está en el compositor | aviso en la esquina | ventana emergente |
| Turno terminado | nada | aviso en la esquina | ventana emergente |
| Sesión que falló o terminó sola | línea en la conversación | aviso en la esquina | ventana emergente |
| Permiso vencido | aviso en la esquina | aviso en la esquina | ventana emergente |
| Versión nueva | aviso en la esquina | aviso en la esquina | nada |
| Confirmación de una acción | aviso en la esquina, 6 s | — | nada |
| Error de una acción | aviso en la esquina | — | nada |

- **Uno por sesión.** Doce permisos de una sesión son un aviso que se renueva con
  su cuenta («3 permisos»), no doce. Es la regla viva de que un aviso repetido no se
  apila, con la sesión y la clase como clave.
- **Turno terminado es nuevo.** Hoy avisan el permiso, la compuerta y el final de
  la sesión (`stores.ts:719-770`). Falta «terminé, te toca», que es lo que más
  espera quien deja una tarea corriendo.
- Cada clase tiene su interruptor en Ajustes. «Te espera» no se puede apagar dentro
  de la ventana, solo fuera.
- Un error que impide enviar un formulario va junto a su campo. No es un aviso.

## D6 — Fuera de la ventana, una ventana emergente propia

Con la ventana de Meltemi sin foco, el aviso aparece en la esquina elegida **de la
pantalla**, en una ventana pequeña de la propia aplicación:

- Sin marco, siempre encima, fuera de la barra de tareas, y **no toma el foco**: lo
  que la persona esté escribiendo en otra aplicación sigue donde estaba.
- Se coloca en el área de trabajo del monitor donde está la ventana de Meltemi, sin
  tapar la barra de tareas ni el Dock. Con la ventana minimizada, en el monitor
  principal.
- Muestra hasta tres avisos, con la misma vida y la misma pausa al pasar el puntero.
- Pulsarla trae Meltemi al frente y abre lo que el aviso nombra. Su X la cierra.
- Al volver el foco a Meltemi, se cierra: lo que quede por ver está en la bandeja.

| Ajuste | Valores | Por defecto |
|---|---|---|
| Fuera de la ventana | ventana de Meltemi, notificación del sistema, nada | ventana de Meltemi |

La notificación del sistema se conserva para quien prefiera el centro de
notificaciones y el «no molestar» de su sistema. También es la salida automática
donde una aplicación no puede colocar su ventana, como en Wayland. En ese modo, la
esquina y la vida las decide el sistema, y Ajustes lo dice.

El parpadeo de la barra de tareas y el título de la ventana (`request_attention`,
`desktop/src/lib.rs:306-326`) siguen como están.

**El texto no cambia de regla.** Lo que se muestra fuera de la ventana dice qué
espera y cuánto, con el proyecto y el agente, y nunca el texto de la instrucción ni
el de la respuesta (`attention-notices`, «El aviso dice el motivo y nada del
trabajo»). Dentro de la ventana, el aviso sí nombra la conversación por su título.

**Alternativa descartada**: solo la notificación del sistema. En Windows su
duración la fija el sistema y en macOS su esquina; no se puede cumplir lo pedido.

## D7 — El aviso lleva, no decide

Pulsar un aviso de «te espera» abre la conversación con el foco en la pregunta. Es
el mismo gesto que la flecha arriba desde el compositor vacío
(`SessionDetail.svelte:874`).

El aviso no trae «Permitir» ni «Rechazar». `permisos-sin-ruido` D9 dejó un solo
lugar para decidir, con el comando o el cambio a la vista. Una ventana que aparece
sola sobre otro trabajo es el peor sitio para aprobar algo.

## D8 — La versión nueva, igual que los demás

`UpdateNotice.svelte` deja su posición fija propia y entra en la región de avisos
con sus tres acciones: «Novedades», «Actualizar» y «Más tarde». Si su vida termina
sin que nadie pulse, cuenta como «Más tarde»: no vuelve a abrirse solo con las
mismas versiones y queda en la barra de estado, como ya exige la spec.

## D9 — Sin movimiento

Un aviso aparece y desaparece de una vez. No hay barra de cuenta atrás. El
vocabulario de movimiento, que es una lista cerrada, no cambia.

## D10 — El terminal y el teléfono

**TUI.** La línea de alerta muestra el aviso durante la vida configurada
(`[notices] life-seconds` en la configuración del usuario; 10 por defecto, 0 para
«hasta que lo cierre») y después se retira. La lista de avisos se acota a 50 y lleva
la cuenta de los no vistos en el pie. La campana del terminal sigue su propia regla.

**Android.** El compañero monta la misma región de avisos, **arriba**, bajo su
cabecera: abajo están la navegación y el compositor. Sustituye a la línea `said`
(`Mobile.svelte:850`), que hoy no caduca. Los vencimientos, que hoy no se ven en el
teléfono, se ven. La esquina no se elige; la vida sí.

## D11 — Accesibilidad

- La región es `aria-live="polite"`; un fallo o un vencimiento, `role="alert"`.
- Un aviso nunca toma el foco. Sus controles se alcanzan con el teclado, y la
  bandeja tiene su entrada en la paleta y su acorde.
- El icono y la palabra dicen la clase. El color no es el único portador.
- Los objetivos táctiles miden 44 px en el teléfono.

## Pantallas

**Aviso en la esquina** (te espera): icono de espera · «Crear tres agentes espera tu
decisión» · «Claude Code · Scheduled · 2 permisos» · «Ir a responder» · X.

**Turno terminado**: «Migrar la cola de avisos terminó su turno» · «Codex ·
meltemi-ide» · «Abrir».

**Vencimiento**: «Venció un permiso en Crear tres agentes» · «Se denegó
`npm install` por falta de respuesta» · «Ver».

**Ventana emergente** (fuera): «Meltemi» · «Claude Code espera tu decisión» ·
«Scheduled · 2 permisos» · «Ir a responder» · X.

**Bandeja de avisos**: título «Avisos» · «3 sin ver» · filas con hora relativa ·
«Vaciar los vistos».

**Ajustes › Avisos**:

- «Dónde aparecen»: «Abajo a la derecha» · «Arriba a la derecha».
- «Cuánto duran»: «10 s» · «15 s» · «20 s» · «Hasta que los cierre».
- «Con Meltemi en segundo plano»: «Ventana de Meltemi» · «Notificación del
  sistema» · «Nada».
- «Qué avisa»: «Algo espera tu decisión» · «Un turno termina» · «Una sesión falla»
  · «Hay una versión nueva».
- «Probar aviso».
- Cuando el sistema lo impide: «Tu sistema tiene bloqueadas las notificaciones de
  Meltemi. Actívalas en Configuración › Notificaciones, o usa la ventana de Meltemi.»

## Lo que no se verificó

- Que Tauri permita crear en las tres plataformas una ventana que no tome el foco,
  quede siempre encima y no aparezca en la barra de tareas, y que exponga el área de
  trabajo del monitor. Es la primera tarea.
- Si en Windows se puede leer que el sistema está en presentación, en pantalla
  completa o en horas de silencio para no mostrar la ventana emergente. Si no se
  puede, se dice en Ajustes y la persona elige la notificación del sistema.
- Que el complemento de notificaciones entregue la pulsación sobre una notificación
  del sistema en las tres plataformas. Hoy no hay ningún manejador registrado.
- El comportamiento en Wayland, que se da por supuesto y no se probó.
- Con lector de pantalla no se probó nada: va en las tareas.

## Lo que la implementación precisó

Donde el diseño no decía cómo, o no se pudo hacer como estaba escrito, se hizo lo
más cercano a su intención. Cada punto dice qué se hizo y por qué.

**La región de avisos**

- La maqueta muestra en cada aviso «Se cierra solo en N s». No se dibuja. D9 dice
  que no hay cuenta atrás, y una región `aria-live` que cambia cada segundo se
  volvería a leer cada segundo.
- La región toma el hueco libre más cercano a la esquina elegida. Además del
  compositor evita una pregunta de permiso listada en la vista, como las de la
  bandeja de permisos. Si no queda un hueco de 56 px, no se muestra y el aviso se
  lee en la bandeja de avisos.
- El aviso de versión nueva no lleva X. «Más tarde» es su cierre. Mientras una
  actualización corre, o su resultado sigue sin leer, el aviso se queda: su plazo
  vuelve cuando ya no hay nada que decir.

**La bandeja de avisos**

- La bandeja lista también los avisos que siguen en la esquina. El contador «+2 más»
  tiene que abrir algo que los muestre. La cuenta de la barra de estado solo suma
  los que ya se fueron sin que nadie los viera.
- Cerrar un aviso con su X lo da por visto: es un gesto de la persona. La maqueta lo
  dejaba como no visto.
- «Vaciar los vistos» conserva lo que estaba sin ver al abrir la bandeja. Sin eso no
  se cumple «Vaciar no borra lo que nadie vio»: para vaciar hay que abrirla, y
  abrirla lo marca todo como visto.
- La tecla es `b`, en el escritorio y en el terminal. El diseño pedía un acorde y no
  lo nombraba; `n` ya es de «nueva sesión» y `a` de los permisos.

**Qué avisa**

- Una sesión que termina por su propia puerta (`ended`) se dice con el tono
  informativo. Una que se interrumpe (`interrupted`) se dice con el de error. Las
  dos responden al interruptor «Una sesión falla» y las dos quedan sin ver hasta
  mirarlas.
- La compuerta avisa dentro de la ventana una vez, cuando empieza a esperar, y su
  aviso se retira cuando deja de esperar. No tiene sesión que pueda estar a la vista.
- El vencimiento de un permiso también avisa fuera de la ventana, como dice la tabla
  de D5. Responde al interruptor «Algo espera tu decisión».
- El turno terminado y el final de una sesión se leen del estado que el daemon
  afirma para toda sesión (`session/state`), no del evento `session_ended`, que solo
  llega a las sesiones que esta conexión observa.

**Ajustes**

- «Avisos» es un destino propio de Ajustes, después de «Cuenta Meltemi». El
  apartado «Avisos de espera», que configura el comando `on-waiting`, sigue en
  «Herramientas».
- Los errores que impiden enviar un formulario pasaron junto a su campo en cuatro
  sitios del escritorio: la instrucción sin proyecto, el vínculo de una suscripción,
  la asignación de una carrera y la acción compuesta de una calle. En el teléfono,
  el destino rechazado y la instrucción que no se pudo enviar.

**Terminal**

- Con `life-seconds = 0` el aviso sigue en la línea de alerta hasta que se abre la
  lista. El terminal no tiene un control para cerrarlo.
- La vida de un aviso empieza en el primer cuadro que lo muestra. Un shell en reposo
  no redibuja, y contar desde su último cuadro lo daría por vencido al llegar.

**Teléfono**

- «Bajo su cabecera» es bajo el título de la pantalla mientras está a la vista, y
  bajo el borde superior cuando se desplazó. El compañero no tiene una barra fija.
- La vida elegida se guarda en el almacenamiento de la webview, igual que el idioma.
  El compañero no tiene un archivo de estado propio en su anfitrión.

**La ventana emergente**

- Se implementó como la midió Windows (`docs/research/ventana-emergente-de-avisos.md`).
  macOS y Linux usan el mismo código y nadie los midió todavía.
- La ventana es un espejo. Los avisos de fuera y sus plazos viven en la webview
  principal, en un segundo tablero con las mismas reglas que el de dentro. El
  anfitrión coloca la ventana y lleva mensajes: no compone texto y no tiene reloj.
- La ventana emergente tiene su propia página (`popup.html`) y un permiso propio en
  `desktop/capabilities/notice.json`, que solo deja escuchar un evento.
- Su creación es un comando asíncrono. En Windows, crear una ventana desde un comando
  síncrono bloquea la aplicación.
- La colocación resta el marco invisible que Windows deja alrededor de una ventana
  sin decoración. Sin eso el aviso queda fuera de su margen, y por una cantidad
  distinta a cada escala.
- Donde el sistema coloca él mismo las ventanas (Wayland) se usa la notificación del
  sistema, y Ajustes lo dice. La regla lee el entorno; no se ejecutó en Wayland.
- Con la notificación del sistema, pulsarla no abre la sesión: el complemento de
  notificaciones no entrega la pulsación en escritorio. Queda dicho en la nota de
  investigación, y resuelve una de las dudas de «Lo que no se verificó».
- «Probar aviso» muestra también la ventana emergente, aunque Meltemi esté al frente.
  Es un ensayo: si esperara a que la ventana perdiera el foco no enseñaría nada.
- No se lee si el sistema está en presentación, en pantalla completa o en horas de
  silencio (tarea 3.5). En Windows se puede, con `SHQueryUserNotificationState`, pero
  hace falta la crate `windows` como dependencia directa o una declaración `unsafe`,
  y el diseño no nombra ninguna. Queda para una decisión del mantenedor.

**Pruebas**

- El escenario `polish-browser.mjs` fallaba a veces antes de este cambio, con «The
  option did not decide»: respondía a un permiso dentro del medio segundo en que la
  superficie no cuenta ninguna respuesta. Ahora espera ese medio segundo antes de
  pulsar. La comprobación es la misma.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Un error se va sin que nadie lo lea | Queda «no visto» en la bandeja, con su cuenta en la barra de estado |
| La ventana emergente tapa una presentación o un juego | Se lee el estado del sistema donde se pueda; opción de notificación del sistema; interruptor |
| Roba el foco al escribir en otra aplicación | La ventana no lo toma; prueba dedicada |
| Doce permisos, doce ventanas | Un aviso por sesión, que se renueva con su cuenta |
| El aviso tapa lo que se lee al final de la conversación | 360 px, una vida corta, pausa al pasar por encima, y la opción de arriba |

## Entregas

1. Avisos flotantes con vida y bandeja, dentro de la ventana. 2. Ajustes y el aviso
de versión. 3. La ventana emergente fuera. 4. Turno terminado y pulsar para ir.
5. TUI y Android. 6. Documentación.
