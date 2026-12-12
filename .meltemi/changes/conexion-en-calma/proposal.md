# conexion-en-calma

> Vía completa: cambia cómo las tres superficies dicen que perdieron al
> daemon y qué pasa con lo que se escribe mientras tanto. Nace de la segunda
> lectura de Orca (`docs/research/comparativo-orca-2026-12-11.md`, brecha
> CN-1). Paraguas: `segunda-lectura-de-orca`.

## Why

Por un túnel SSH, por una malla o por la red de un tren, la conexión con el
daemon se cae y vuelve. Meltemi reconecta bien, con espera creciente y sin
perder la cola de permisos. Lo que hace mal es contarlo:

- **Parpadea.** Una caída de un segundo cambia el chip, enciende el banner y
  lo apaga. Quien mira aprende que la señal roja no significa nada.
- **No dice qué pasó.** «Desconectado» cubre por igual una máquina apagada,
  una clave rechazada y una versión de protocolo distinta, que tienen tres
  remedios diferentes.
- **Lo escrito mientras tanto se pierde o se rehúsa.** Una dirección enviada
  con la conexión caída no espera: falla, y hay que acordarse de repetirla.

Orca tiene un «estado en calma» —la caída solo se muestra si dura más que una
reconexión normal, y no se retira de golpe— y entrega lo tecleado sin conexión
una vez y en orden. Y dice algo que Meltemi debería decir igual de claro:
perder el contacto con una máquina no prueba que su trabajo se detuviera.

## What Changes

- **La caída se revela con calma**: el chip pasa a «reconectando» al instante,
  sin alarma; el banner de daemon inalcanzable aparece solo si la caída supera
  un umbral, permanece un mínimo una vez mostrado, y no se retira en el mismo
  instante en que vuelve la conexión. Los tres tiempos son tokens declarados.
- **Cada causa con su palabra y su remedio**: máquina sin respuesta, clave
  rechazada, comando de transporte que murió, versión de protocolo distinta
  (diciendo qué lado actualizar). El diagnóstico que el transporte ya propaga
  llega entero a la pantalla.
- **El trabajo sigue**: mientras no hay conexión, las sesiones muestran su
  último estado conocido con su hora, y la interfaz dice que lo que ve puede
  estar atrasado. No las pinta como detenidas.
- **Lo escrito espera a la vista**: una dirección o una respuesta enviada sin
  conexión queda en una cola local visible, y al volver se entrega una sola
  vez y en orden. Si una falla, la cola se detiene ahí hasta que la persona
  reintenta o la retira. Una decisión de permiso **no** se encola: se decide
  con el daemon delante o no se decide.
- **Las tres superficies**: escritorio, TUI y compañero, con los mismos
  tiempos y las mismas palabras.

## Diseño

- El banner es un error que persiste; el chip es estado: símbolo más palabra,
  y su cambio se anuncia una vez, no en cada reintento.
- Ningún elemento cambia de sitio cuando el banner entra o sale: su espacio
  está reservado o superpuesto sin empujar el contenido.
- La cola local muestra cada elemento con su estado; nada se borra al fallar.
- En el compañero, los estados de la máquina caben en una tarjeta con su
  acción a 48 dp, y volver al primer plano revisa la conexión antes de dar
  nada por bueno.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `gui-shell`: MODIFIED «Desconexión ruidosa y streaming honesto» (la
  revelación con umbral) y + la cola local.
- `tui-shell` y `mobile-companion`: + lo mismo.
- `remote-access`: + las causas de una máquina inalcanzable, con su remedio.

## Impact

- Archivos: `core/meltemi-client/` (estados y causas), `tui/src/shell/`,
  `desktop/ui/src/lib/{daemon,stores,machines,via}.ts`, los componentes de
  banner y barra de estado, `docs/acceso-remoto.md`.
- Cero dependencias; cero cambios en el daemon.
- Riesgo: esconder una caída real unos segundos. El chip cambia al instante;
  lo que espera es la alarma.
- Riesgo: entregar dos veces una dirección tras reconectar. Cada elemento de
  la cola lleva un identificador y la entrega es idempotente, con su prueba.

## Fuera de alcance

- Encolar decisiones de permiso sin conexión.
- Reconectar en segundo plano con el teléfono suspendido: la spec dice que
  suspendida no es conectada.
- Reenvío de puertos de servidores de desarrollo.
- Cambiar el transporte: sigue siendo el SSH del usuario.
