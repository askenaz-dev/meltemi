# Tareas — actualizar-desde-el-cliente

Un commit atómico por tarea, con referencia `(actualizar-desde-el-cliente <tarea>)`
y sin trailers de co-autoría.

## 1. Artefactos

- [x] 1.1 Proposal, design, specs y tareas; los requisitos del IDE pasan del
  paraguas a esta change

## 2. El cliente

- [x] 2.1 Versiones, piezas instaladas y canal de cada una (design D2, D3)
- [x] 2.2 La consulta con `curl`, el informe, la caché y la clave de
  `config.toml` (D1, D4, D5)
- [x] 2.3 Descarga y verificación: checksum de la misma release y atestación si
  está `gh` (D6)
- [x] 2.4 Aplicar por canal: núcleo en su carpeta, MSI, DMG, deb, npm y comandos
  (D7)

## 3. Superficies

- [x] 3.1 `meltemi update --check` y `meltemi update`, con `--yes`, `--json` y el
  código 16 (D8)
- [x] 3.2 Escritorio: comandos, aviso flotante y sección en Ajustes, EN y ES (D9)

## 4. Release

- [x] 4.1 `meltemi-desktop-Windows.zip` en cada release y en el build de
  integración (D10)

## 5. Documentación y cierre

- [x] 5.1 Qué se consulta, qué viaja, cómo se apaga y cómo se aplica cada canal
  (§9), en EN y ES
- [x] 5.2 Probado en Windows contra una release publicada: consulta, aviso,
  núcleo reemplazado en su carpeta desde una versión vieja con sesiones vivas, y
  checksum alterado rechazado. Nota en `docs/qa/`
- [ ] 5.3 `meltemi validate` y `verify` con daemon aislado
