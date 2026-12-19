# Tasks — pruebas-sin-restos

## 1. El estado de prueba

- [ ] 1.1 Una carpeta por proceso que ninguna corrida anterior usó, y el barrido de
  las de más de un día (design D1, D2), con pruebas — gate: una prueba falla si la
  carpeta se deduce otra vez solo del número de proceso
- [ ] 1.2 `identity_exec` pregunta dónde va su configuración (D3) — gate:
  `cargo test -p meltemi --test identity_exec` verde

## 2. Cierre

- [ ] 2.1 `e2e_permisos` cien veces seguidas sin fallos; `cargo fmt --check`, clippy
  `-D warnings` y la suite completa del workspace; `meltemi validate` limpio
- [ ] 2.2 La entrada en `docs/plan-de-cambios.md` y el archivo fechado a mano, porque
  `meltemi archive` rehúsa una change sin deltas
