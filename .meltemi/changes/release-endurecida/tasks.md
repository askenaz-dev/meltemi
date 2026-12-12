# Tareas de release-endurecida

Los commits de implementación referencian la tarea `(release-endurecida N.M)`.

## 1. Compilación y artefactos

- [ ] 1.1 Activar CFG en las compilaciones MSVC de los binarios publicados y medir huella y arranque.
- [ ] 1.2 Fijar la herramienta de inventario, compilar con ella y extraer SBOM de los binarios finales.
- [ ] 1.3 Separar los símbolos de Linux y macOS y verificar que corresponden al ejecutable publicado.

## 2. Verificación

- [ ] 2.1 Bloquear la publicación ante mitigaciones ausentes o cabeceras ilegibles.
- [ ] 2.2 Verificar que los nuevos artefactos se incluyen en SHA256SUMS y en la atestación.
- [ ] 2.3 Documentar la inspección y publicar el informe de medición con sus comandos.
