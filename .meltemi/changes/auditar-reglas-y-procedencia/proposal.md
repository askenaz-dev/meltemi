# auditar-reglas-y-procedencia

> Vía completa: toca el registro de sesión. Nace de los límites que
> `aprobador-en-el-cli` declaró al cerrar (design D1 y D5). **Recortada el
> 2026-12-19**: dos de sus tres puntos —el rastro de una regla creada y el fallo
> al escribirla— los hizo `permisos-sin-ruido` (D6).

## Why

**La denegación de un cliente sin terminal parece una persona.** El CLI sin
terminal responde el push con el rechazo del agente, y el log lo anota
`decidedBy: client`, igual que una tecla pulsada. Quien audita una sesión no
puede distinguir a alguien que dijo que no de un script donde nadie miraba.

## What Changes

- La respuesta del push puede declararse desatendida (aditivo); el daemon la
  anota con una procedencia propia, distinta de la de una persona.
- Las superficies que muestran quién decidió dicen la diferencia.

## Capabilities

### Modified Capabilities

- `permission-rules`: procedencia de un cliente sin humano.

## Impact

- `proto/`, `core/meltemid/src/{acp.rs,pending.rs}`, el aprobador del CLI y las
  palabras de la conversación.
