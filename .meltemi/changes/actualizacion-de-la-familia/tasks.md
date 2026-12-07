# Tareas — actualizacion-de-la-familia

Paraguas: cada bloque es una change propia en su repositorio, con sus artefactos y su
PR. Un commit atómico por tarea, con referencia `(<change> <tarea>)` y sin trailers de
co-autoría.

## 1. Del propietario, antes

- [ ] 1.1 *(propietario)* Crear el repositorio público solo de releases de Forge y la
  credencial con la que CI de `meltemi-forge` publica en él (design, decisión 1)

## 2. IDE — `actualizar-desde-el-cliente`

Se hacen en esa change, con sus propios artefactos y su PR; se marcan aquí
cuando se archive.

- [x] 2.1 El módulo de actualización en el crate cliente: qué está instalado y cómo,
  qué hay de nuevo, descarga con el `curl` del sistema y verificación (design D1–D4)
- [x] 2.2 `meltemi update --check` y `meltemi update`, con `--yes` y `--json`
- [x] 2.3 El aviso del escritorio y su sección en Ajustes, con el interruptor
- [x] 2.4 Aplicar: MSI, DMG, deb, núcleo por script y CLI de Diagrams por npm
- [x] 2.5 El escritorio sin instalador como recurso de cada release
- [x] 2.6 Documentar qué se consulta, cómo se apaga y qué se envía (§9)

## 3. Diagrams — `runtime-portatil-y-skills-al-dia`

- [ ] 3.1 El runtime portátil de Windows y su `runtime.json`, generados en CI y
  publicados con cada release
- [ ] 3.2 `mdg skill install` deja la versión y la huella del contenido; una orden
  actualiza solo las copias que no se cambiaron

## 4. Forge — `paquete-que-se-actualiza`

- [ ] 4.1 El paquete se construye en CI a partir de releases publicadas, con su
  `bundle.json`, y se publica en el repositorio de releases
- [ ] 4.2 El guion de actualización en su carpeta, que conserva `local\` y vuelve a la
  versión anterior si la nueva no arranca
- [ ] 4.3 Adoptar la versión nueva de un perfil en un proyecto (`init --upgrade`),
  conservando las huellas de las sesiones anteriores

## 5. IDE — el paquete de Forge

- [ ] 5.1 El cliente reconoce que corre dentro de un paquete de Forge y lo actualiza
  entero; ofrece adoptar perfiles nuevos por proyecto

## 6. Cierre

- [ ] 6.1 Probado de punta a punta en Windows: un paquete de Forge viejo se actualiza a
  uno nuevo sin perder sesiones ni proyectos, y un MSI viejo se actualiza a uno nuevo.
  Nota en `docs/qa/`
- [ ] 6.2 `meltemi validate` y `verify`; archivar
