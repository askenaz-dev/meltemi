# markdown-que-se-lee

> Vía rápida (fast-forward): deltas solo ADDED sobre `gui-shell`, cero daemon, cero
> contrato. Sale de `buscar-y-leer`, que ya la nombraba así, para entregarse con la
> tanda de la pantalla de sesión (`docs/plan-de-cambios.md`).

## Why

Los agentes responden en Markdown y la conversación lo muestra crudo: `**Label:**`,
guiones por viñetas, cercas de código y tablas hechas de barras. Es texto de más que el
lector tiene que limpiar con la vista.

## What Changes

- Los mensajes del agente se leen con su formato: encabezados, listas, citas, tablas,
  código con botón de copiar y énfasis.
- «Ver texto» muestra un turno como el agente lo escribió.
- Un mensaje que todavía llega se lee igual: lo que no cerró es texto.
- El HTML de un mensaje se ve como texto. Un enlace dice adónde apunta y no se sigue, y
  una imagen es sus palabras y su dirección: el webview no alcanza ningún origen.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `gui-shell`: + requisito «Los mensajes del agente se leen con su formato».

## Impact

- Archivos: `desktop/ui/src/lib/markdown.ts` y `components/Markdown.svelte` (nuevos),
  `views/SessionDetail.svelte`, `messages.ts`.
- Dependencia directa nueva, sin paquete nuevo: `@lezer/markdown` 1.7.2 (design D2).

## Fuera de alcance

- Las imágenes locales de un mensaje y la vista previa en el editor: siguen en
  `buscar-y-leer`.
- Colorear el código.
