# Tasks — pruebas-sin-restos

## 1. El estado de prueba

- [x] 1.1 Una carpeta por proceso que ninguna corrida anterior usó, y el barrido de
  las de más de un día (design D1, D2), con pruebas — gate: una prueba falla si la
  carpeta se deduce otra vez solo del número de proceso
  <!-- 2026-12-19: tres pruebas en `test_state`. Con el nombre otra vez hecho solo
  del número, `a_process_with_a_number_somebody_had_finds_nothing` falla. -->
- [x] 1.2 `identity_exec` pregunta dónde va su configuración (D3) — gate:
  `cargo test -p meltemi --test identity_exec` verde
  <!-- 2026-12-19: verde. -->

## 2. Cierre

- [x] 2.1 `e2e_permisos` cien veces seguidas sin fallos; `cargo fmt --check`, clippy
  `-D warnings` y la suite completa del workspace; `meltemi validate` limpio
  <!-- 2026-12-19: 150 corridas seguidas sin fallos, en el equipo donde antes fallaban
  3 de 35 y con sus 5.332 carpetas antiguas en su sitio, que siguen siendo 5.332.
  Suite completa en Windows: 1.758 pasan, 0 fallan, 1 ignorada. fmt y clippy limpios,
  `validate` limpio con un daemon aislado. En macOS y Linux, lo que diga el CI. -->
- [x] 2.2 La entrada en `docs/plan-de-cambios.md` y el archivo fechado a mano, porque
  `meltemi archive` rehúsa una change sin deltas
  <!-- 2026-12-19: entrada junto a `permisos-sin-ruido`; movida a mano al histórico
  fechado, como `seguir-y-cancelar-sin-carrera`. -->
