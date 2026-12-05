# abiertas-plegadas

> Vía completa, por el criterio: lleva un delta MODIFIED sobre `gui-shell`. El
> propietario decidió el comportamiento el 2026-12-04. Los cuatro artefactos se
> presentan juntos en el PR porque el cambio cabe en una sección, y se aprueban al
> integrarlo. Tercera de la tanda de la pantalla de sesión
> (`docs/plan-de-cambios.md`).

## Why

La barra lateral repite las pestañas abiertas: ya están en la tira, encima de la
vista, y cada sesión está también en el árbol de su proyecto. Con tres sesiones
abiertas, «Abiertas (3)» ocupa cuatro líneas y empuja el árbol hacia abajo. Es parte
del ruido que el propietario reportó.

## What Changes

- La sección se pliega desde su título, que conserva la cuenta.
- Nace plegada y recuerda la elección.
- Desplegada es la de siempre: mismas filas, mismo orden, mismo cierre.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `gui-shell`: el requisito «Las pestañas abiertas se gobiernan desde la barra» dice
  que la sección se pliega.

## Impact

- `desktop/ui/src/lib/components/Sidebar.svelte`, `ui-state.ts`,
  `desktop/src/uistate.rs` (un campo con valor por defecto).
- Un perfil existente verá la sección plegada hasta que la abra.

## Fuera de alcance

- Quitar la sección: quien gobierna muchas pestañas desde la barra la sigue teniendo.
