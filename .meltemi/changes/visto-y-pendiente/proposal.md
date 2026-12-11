# visto-y-pendiente

> Vía completa: el daemon gana memoria de lo visto (§4) y las tres superficies
> ganan una forma común de decir qué espera a una persona. Nace de la segunda
> lectura de Orca (`docs/research/comparativo-orca-2026-12-11.md`, brecha
> AT-1). Paraguas: `segunda-lectura-de-orca`. Va después de
> `escritorio-que-recuerda`, que trae la bandeja de avisos con historial.

## Why

Meltemi sabe decir qué pide cada sesión —espera tu decisión, espera tu
instrucción, trabaja, se detuvo— y avisa cuando hace falta. Lo que no sabe es
si la persona **ya lo vio**:

- Una sesión que terminó hace una hora y una que terminó ayer y ya se revisó
  se ven iguales: «detenida». Con seis agentes en paralelo, saber cuál falta
  mirar es memoria de la persona.
- El aviso suena aunque se esté mirando esa misma sesión, y suena seis veces
  si seis sesiones terminan a la vez.
- No se puede silenciar una sesión ruidosa ni un proyecto entero.
- Una sesión «trabajando» que no emite nada desde hace media hora se ve igual
  que una que emitió hace un segundo.

Orca resuelve esto con una política única de atención: no leídos con motivo,
acuse automático solo si hubo teclado o ratón de verdad, enfriamiento de
ráfagas, silencio, y evidencia que envejece. Lo que Meltemi tiene que hacer
distinto es dónde vive el «visto»: en el daemon, porque lo que se vio en el
teléfono no debe seguir pendiente en el escritorio.

## What Changes

- **Sin ver**: una sesión que termina, falla o queda esperando lleva la marca
  hasta que alguien la mira. El daemon la recuerda por sesión; verla en una
  superficie la quita en todas.
- **Acuse con presencia**: una sesión a la vista solo se da por vista si hubo
  actividad real de la persona hace poco. Una ventana abierta en un escritorio
  vacío no acusa nada.
- **Silenciar**: una sesión o un proyecto, hasta que se levante. Lo silenciado
  no avisa ni cuenta en la insignia, y lo dice donde está.
- **Reglas del aviso**, de ámbito usuario: solo si no estoy, nunca para la
  sesión que estoy viendo, y un enfriamiento que junta una ráfaga en un aviso
  con cuenta. El contenido del aviso sigue siendo el publicado: motivo y nada
  del trabajo.
- **La bandeja de atención**: una sola lista, en el orden de señales vigente,
  de lo que espera a una persona en todos los proyectos: permisos, preguntas,
  sesiones terminadas sin ver, errores. Cada fila lleva a su sitio.
- **Insignia de espera** en el icono de la app, donde la plataforma la da de
  forma fiable; donde no, se declara.
- **La señal envejece**: el daemon publica cuándo llegó la última señal de
  cada sesión, y una que trabaja en silencio más allá de un umbral lo dice:
  «sin señales desde hace 34 min». No afirma que se colgó: dice lo que sabe.

## Diseño

- «Sin ver» es glifo más palabra, nunca solo un punto de color.
- La cuenta que cambia se anuncia como frase completa («3 sesiones te
  esperan»), una sola región viva, sin mover el foco.
- La bandeja no anima su disposición mientras se decide un permiso (regla
  vigente); las filas llegan en seco.
- Marcar como visto tiene deshacer; silenciar es reversible desde el mismo
  sitio.
- Más de 50 filas, virtualizadas. Cada fila es alcanzable y accionable con el
  teclado.
- Un destino de navegación no disponible explica por qué en lugar de
  ocultarse.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `attention-notices`: + sin ver, silencio, reglas de entrega y enfriamiento.
- `session-history`: + lo visto y el instante de la última señal, por
  contrato.
- `gui-shell` y `tui-shell`: + la bandeja de atención, las marcas y la
  insignia.
- `cli-contract`: + `sessions --unseen` y el verbo para marcar.
- `mobile-companion`: + la marca y la cuenta, dentro de «monitorear».

## Impact

- Archivos: `core/meltemid/` (registro e índice de sesiones),
  `proto/schemas/v1`, `tui/`, `desktop/ui/src/lib/{attention,notices,
  session-state,stores}.ts`, `components/Sidebar.svelte`, `desktop/src/`
  (insignia), `docs/`.
- Dependencias: ninguna prevista; la insignia usa lo que Tauri ya ofrece.
- Riesgo: una marca que no se quita y enseña a ignorarla. El acuse es
  conservador pero existe, y «marcar todo como visto» está a un gesto.
- Riesgo: confundir «sin señales» con «colgado». La frase dice el hecho y el
  tiempo, y no cambia el estado de la sesión.

## Fuera de alcance

- Sonidos a medida y volumen.
- Un tablero kanban de estados editables.
- Orden «inteligente» de la barra lateral: las cubetas por señal ya ordenan.
- Avisos al teléfono: siguen siendo el comando del usuario
  (`aviso-de-espera-opt-in`); esta change solo le da mejores reglas.
