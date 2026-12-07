# conversacion-en-calma

> Vía rápida (fast-forward): deltas solo ADDED sobre `gui-shell`, cero daemon,
> cero contrato, cero dependencias. Segunda de la tanda de la pantalla de sesión
> (`docs/plan-de-cambios.md`); se apila sobre `pantalla-quieta`.

## Why

El propietario dijo de la pantalla de sesión: «hay mucho ruido, mucho texto». En
su propia sesión —un prompt, cinco herramientas y una respuesta— la conversación
enseña veintitantos bloques. El registro explica por qué:

1. **Cada permiso parte el turno en dos.** `conversation.ts` cierra el turno del
   agente al llegar una petición y otra vez al decidirse. La actualización que
   sigue ya no encuentra su herramienta y pinta una píldora con el identificador:
   `toolu_01EcJtKgD2s2miBDpW8JEhmq · completed`.
2. **Un permiso que decidió una regla ocupa una tarjeta entera**, titulada
   «Bandeja de permisos», con la regla escrita como JSON.
3. **Los eventos de sistema salen con su nombre de contrato y su JSON**:
   `agent_process {"pid":7772,"binary":…}`. Al abrir una sesión son cinco líneas.
4. **Se repite lo que no cambia**: el nombre del agente en cada trozo, «turno
   cerrado: completed», el identificador donde la spec pide el título.

## What Changes

- **Una herramienta es una fila**, de principio a fin: estado con glifo, qué hizo
  y sobre qué, con rutas relativas al proyecto. El identificador no se imprime.
- **El permiso va con su herramienta.** Mientras espera una decisión es la tarjeta
  de siempre, con sus opciones. Decidido, queda en una línea junto a la
  herramienta: resultado y quién decidió, con la regla en palabras al desplegar.
- **Los eventos de sistema se dicen en palabras**, y los que solo describen la
  sesión se pliegan en una línea. Un tipo desconocido conserva su nombre crudo.
- **Lo que no cambia se dice una vez**: el nombre del agente por racha y el cierre
  del turno con su motivo, sin más.
- **La cabecera nombra el trabajo** con el título de la sesión, como ya pide
  `gui-shell`, y la cuenta de eventos queda en el registro, que es lo que cuenta.

El log de operador no cambia: completo y crudo, a un gesto.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `gui-shell`: + requisitos «Una herramienta se lee en una fila», «El permiso se
  lee con la herramienta que lo pidió» y «Los eventos de sistema se dicen en
  palabras».

## Impact

- Archivos: `desktop/ui/src/lib/conversation.ts`, `turn-signal.ts`,
  `event-words.ts` (nuevo, puro), `views/SessionDetail.svelte`, `messages.ts`.
- El compañero móvil reutiliza la vista y hereda el cambio.

## Fuera de alcance

- Resultado, diff, cronómetro, lotes y subagentes en la fila de una herramienta:
  `herramientas-a-la-vista`.
- Markdown renderizado: `markdown-que-se-lee`.
