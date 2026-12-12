# Diseño de release-endurecida

## Compilación y medición

Activar `-C control-flow-guard` para los destinos Windows MSVC que salen de release. Combinar
el flag con las opciones presentes en esa ruta de compilación. Inspeccionar los ejecutables
resultantes y la tabla de configuración de carga. Medir el tamaño y el arranque en frío del
daemon y del escritorio en el mismo equipo, con el mismo comando y número de repeticiones
para la línea base y la compilación modificada.

Usar una versión fijada de cargo-auditable como herramienta de compilación. El empaquetado
extrae el inventario de cada binario final y genera su SBOM CycloneDX. Las herramientas de
compilación quedan fuera del árbol de dependencias de los binarios.

## Símbolos y artefactos

En Linux conservar los símbolos en un recurso de depuración separado, con la referencia
de depuración del ejecutable apuntando al nombre del recurso. En macOS producir un dSYM y
comprobar que coincide su UUID con el ejecutable que se empaqueta. Extraer el inventario
de dependencias después de despojar los binarios. En Windows conservar la referencia
al nombre del PDB, sin la ruta de compilación.

Guardar el SBOM y el recurso de símbolos junto a los demás artefactos de la release.
El paso existente de publicación los incorpora al SHA256SUMS y a la atestación. La
nueva verificación se ejecuta en cada job de empaquetado, antes de subir los artefactos.

## Guarda de empaquetado

Usar los inspectores de la cadena de herramientas de cada runner. Rechazar ausencias o
errores de lectura tanto como una mitigación apagada. En ELF exigir RELRO y enlace inmediato,
comprobar la pila no ejecutable y distinguir los ejecutables PIE de una biblioteca compartida.
En PE comprobar ASLR, NX, CFG y la tabla de configuración. En Mach-O comprobar PIE en cada
arquitectura del ejecutable publicado. Todavía se medirán las abstracciones de inspección
existentes antes de elegir la forma de integrar los inspectores.

[Rustc Codegen Options](https://doc.rust-lang.org/rustc/codegen-options/index.html)
[cargo-auditable](https://github.com/rust-secure-code/cargo-auditable)
