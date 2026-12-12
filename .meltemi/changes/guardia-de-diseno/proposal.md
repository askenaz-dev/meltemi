# guardia-de-diseno

> Vía completa: convierte el design system, que hoy es norma leída por
> personas, en una lista de entrega y en comprobaciones que corren solas.
> Implementa los dos requisitos del paraguas `segunda-lectura-de-orca`
> («Lista de entrega de diseño» en `gui-shell` y en `mobile-companion`). Nace
> de la directiva del propietario del 2026-12-11 y de la brecha DS-1 del
> informe. Va segunda: antes que cualquier change de superficie del plan.

## Why

El propietario pidió que ninguna mejora del escritorio o del compañero entre
sin respetar buenas prácticas de diseño. Hoy eso depende de quien revise:

- El design system (`design-system/`, `docs/ux/design-system.md`) declara
  contraste AA, foco visible, medidas y movimiento, pero ninguna prueba
  recorre la tabla de tokens ni mide un botón.
- El compañero reutiliza el frontend del escritorio: una change pensada para
  una ventana de 1 200 px puede dejar un control de 28 px en un teléfono sin
  que nadie lo vea.
- El smoke visual existe y es manual. Encontró defectos reales (la barra de
  gestos cruzando dos etiquetas, el saludo que volvía en cada ventana), pero
  solo cuando alguien lo corrió.

Aplicar la habilidad `ui-ux-pro-max` al design system dejó una lista corta de
reglas que hoy no están cubiertas (informe, sección 7). Orca tiene 519
fixtures de captura de componentes; Meltemi no necesita eso, pero sí necesita
que la regla muerda sola.

## What Changes

- **`docs/ux/lista-de-entrega.md`**: cada regla con su razón, su umbral y cómo
  se comprueba, en dos secciones (escritorio y compañero). Es lo que el design
  de toda change de superficie cita.
- **Contraste calculado**: una prueba lee los tokens de `app.css` en claro y
  en oscuro y calcula cada par declarado de texto, glifo o borde con su fondo.
  Un token nuevo sin par declarado falla.
- **Teclado y objetivos medidos**: sobre el smoke que ya existe, un recorrido
  por vista comprueba que todo control recibe foco, que el foco se ve y no
  queda tapado, que los diálogos lo atrapan y lo devuelven, y que cada
  objetivo de puntero mide lo que debe.
- **El compañero, medido**: en el emulador, a 375 px, en apaisado y con el
  texto del sistema al máximo: objetivos táctiles, separación, zonas seguras,
  recortes de texto.
- **Fixtures de estrés**: texto largo (rutas, identificadores, idiomas que
  expanden) y una lista de 500 elementos.
- **Lint de literales**: ninguna duración ni color en crudo en un componente;
  todo sale de un token.
- **Nace reportando**: la guarda publica su informe en cada PR y pasa a
  bloquear regla por regla, cuando esa regla está en verde. El orden de
  activación se declara.

## Diseño

Esta change es la regla; no dibuja nada. Lo único que añade a la interfaz es
lo que haga falta para pasar su propia vara, y eso se reporta como hallazgo
con su change, no se arregla aquí.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `gui-shell` y `mobile-companion`: implementa los requisitos que añade el
  paraguas, y enlaza cada escenario con su prueba.

## Impact

- Archivos: `docs/ux/`, `desktop/tests/`, `desktop/ui/scripts/` y
  `desktop/ui/tests/`, `scripts/` (smoke), los workflows de CI.
- Dependencias: ninguna nueva; usa el runner de pruebas de Node y el método
  CDP que el smoke ya emplea.
- Riesgo: pruebas de interfaz frágiles en tres plataformas. La medición
  automática corre en un solo sistema, y lo que solo se ve en otro se declara
  como pierna manual.
- Riesgo: poner en rojo vistas que hoy se dan por buenas. Por eso nace
  reportando.

## Fuera de alcance

- Rediseñar una vista, cambiar tokens o tocar la marca.
- Comparación de capturas píxel a píxel.
- Auditar el sitio web: es de meltemi-web.
- Las recomendaciones de la habilidad que se rechazan (fuentes remotas,
  acento verde, tema oscuro por defecto), con su razón en el design del
  paraguas.
