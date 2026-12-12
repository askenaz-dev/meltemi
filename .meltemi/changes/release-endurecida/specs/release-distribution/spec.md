## ADDED Requirements

### Requirement: Los binarios publicados declaran su endurecimiento y sus dependencias, y la release lo comprueba

El pipeline SHALL comprobar en cada binario nativo publicado las mitigaciones de su plataforma
antes de subirlo. Cada binario SHALL incluir su inventario de crates y versiones. La publicación
SHALL incluir el SBOM y los símbolos de depuración separados en su conjunto de artefactos
verificables.

#### Scenario: Falta una mitigación

- **CUANDO** un PE carece de ASLR, NX o CFG, un ELF carece de PIE, NX o RELRO completo, o un Mach-O carece de PIE
- **ENTONCES** falla el empaquetado antes de la publicación

#### Scenario: Se auditan las dependencias de una release

- **CUANDO** una persona inspecciona el ejecutable publicado o su SBOM
- **ENTONCES** obtiene el inventario de crates y versiones de ese ejecutable

#### Scenario: Se recuperan los símbolos de un ejecutable

- **CUANDO** una persona depura una versión de Linux o macOS
- **ENTONCES** puede verificar y descargar el recurso de símbolos correspondiente al ejecutable despojado

#### Scenario: Se habilita CFG en Windows

- **CUANDO** se publica la primera release con CFG
- **ENTONCES** el informe registra la comparación de tamaño y arranque con los presupuestos vigentes
