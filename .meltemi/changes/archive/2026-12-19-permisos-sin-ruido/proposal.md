# permisos-sin-ruido

> Vía completa: cambia el motor de permisos, el contrato y las cuatro
> superficies. Nace del análisis
> `docs/research/replanteo-sesiones-y-flota-2026-12-18.md`. Absorbe
> `regla-precisa-en-la-bandeja` entera y dos de los tres puntos de
> `auditar-reglas-y-procedencia`. Diseño aprobado por el mantenedor el 2026-12-19.

## Why

El mantenedor grabó una sesión real: crear tres archivos pidió doce permisos, y
lo resumió como «cien veces». Leído el código y el registro de esa sesión, hay
cuatro causas, y debajo un problema de seguridad.

**1. Una llamada pregunta dos veces.** Cuatro de las doce peticiones eran
repeticiones exactas. El adaptador de Claude pregunta desde dos sitios: un
gancho previo a cada herramienta (`gate.rs`) y la herramienta de permisos del CLI
(`shim.rs`). El comentario del código supone que, si el gancho permite, el CLI no
vuelve a preguntar. La documentación oficial dice lo contrario para las rutas que
el CLI protege, y `.claude/` es una. Las cuatro parejas tocan `.claude/agents/`.

**2. «Permitir siempre» no existe en la práctica.** La conversación solo ofrece
lo que ofrece el agente, y Claude ofrece «una vez» y «rechazar». La bandeja
ofrece una regla tras tres aprobaciones iguales, y para una edición esa regla es
«permitir toda edición», sin ruta. Además, una regla guardada no rige hasta la
siguiente sesión.

**3. La autonomía deja sin efecto las reglas.** Con cualquier modo activo, un
comando pregunta aunque una regla del usuario lo permita. Quien elige «Semi»
para que le pregunten menos pierde sus reglas de comandos.

**4. Todo pregunta, incluso leer.** Buscar un archivo del proyecto pide permiso.
La autonomía se elige al crear la sesión, en un menú plegado, y no se puede
cambiar después.

**El problema de seguridad.** Una prueba directa sobre el motor vigente dio esto:

| Petición, sin regla del usuario | Semi | Autónomo |
|---|---|---|
| Editar un archivo fuera del proyecto | pregunta | **concede** |
| Herramienta MCP sin comando | pregunta | **concede** |
| Editar con una ruta que sale por `..` | **concede** | **concede** |
| Escribir en `.git/hooks/` o `.claude/settings.json` | **concede** | **concede** |
| Escribir el archivo de reglas de Meltemi | **concede** | **concede** |

La spec viva ya exige que lo que sale del árbol pregunte en todos los modos, así
que las tres primeras filas son un defecto. Las dos últimas permiten que un
agente se conceda permisos o deje algo que se ejecuta después. Hoy pocos lo
encuentran porque la autonomía está escondida; este cambio la pone a un gesto, y
por eso lo cierra primero.

## What Changes

- **Se cierran los huecos.** Lo de fuera del proyecto y lo que no se puede
  clasificar pregunta en todos los modos. La contención se comprueba con la ruta
  resuelta. Los archivos que cambian lo que el agente puede hacer solo se abren
  con una regla que los nombra, y las reglas de Meltemi, con ninguna.
- **Una llamada se pregunta una vez.** El adaptador reconoce la segunda consulta
  del CLI por la misma llamada y contesta con la decisión que ya se tomó.
- **«Permitir siempre» es una regla de Meltemi.** Se ofrece en la conversación,
  desde la primera petición, con su alcance en palabras. Para esta sesión es un
  gesto; para el proyecto pide confirmación. Rige de inmediato y queda en el
  registro.
- **Una regla vale en todos los modos salvo el manual.**
- **Leer y buscar dentro del proyecto deja de preguntar**, salvo en manual y
  salvo los archivos que suelen guardar secretos.
- **La autonomía está a la vista y se cambia en la sesión abierta**, desde el
  compositor. Cuando un modo habría evitado varias preguntas, se ofrece.
- **Se ve lo que se aprueba**: el comando entero, o el cambio del archivo.
- **Una petición se decide en un solo lugar de la conversación.**

## Capabilities

### Modified Capabilities

- `permission-rules`: reglas de sesión, vigencia inmediata, modos y reglas
  compuestos, rutas que gobiernan, lecturas, oferta única de regla y auditoría.
- `own-adapters`: una pregunta por llamada y hechos completos en la petición.
- `gui-shell`, `mobile-companion`, `tui-shell`, `cli-contract`: la regla, el
  contenido y la autonomía en cada superficie.

## Impact

- `core/meltemi-adapters/src/claude/`, `core/meltemid/src/{permissions,acp,
  pending,session,server}.rs`, `proto/`, `tui/`, `desktop/ui/` (escritorio y
  Android), `docs/`.
- Sin dependencias nuevas y sin red. La constitución no cambia.
- Seis entregas, cada una publicable por separado. La primera cierra los huecos.

## Fuera de alcance

- **Un modo sin preguntas.** Un comando sin regla seguirá preguntando, porque
  §3 de la constitución lo exige incluso en autónomo. Es el cambio siguiente,
  `modo-sin-preguntas`, y necesita una enmienda firmada por el mantenedor.
- **Reconocer comandos «de solo lectura».** Exige interpretar el shell, y un
  intérprete que se equivoca concede.
- **Confiar o no en las reglas que trae un repositorio ajeno.** Un proyecto
  clonado puede traer `.meltemi/permissions.toml` con reglas `allow`. Es un riesgo
  anterior a este cambio y queda anotado como propuesta futura.
- La procedencia de un cliente sin terminal sigue en
  `auditar-reglas-y-procedencia`.
