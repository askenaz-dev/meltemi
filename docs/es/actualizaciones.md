# Actualizaciones

[English](../actualizaciones.md)

Cuando hay una versión nueva, el escritorio lo dice en un aviso flotante. Para consultar a
mano, usa **Ayuda › Actualizaciones** o **Ajustes › Actualizaciones**. La CLI y el escritorio hacen las
consultas. El daemon permanece sin acceso de red.

## Qué se consulta

| Pieza | Quién la consulta | De dónde sale su última versión |
|---|---|---|
| Núcleo (`meltemi`, `meltemid` y los dos adaptadores) | la CLI y el escritorio | el manifiesto de la última release del IDE |
| Escritorio | el escritorio | el mismo manifiesto |
| CLI de Diagrams (`mdg`) | los dos, cuando `mdg` está en tu `PATH` | la etiqueta `latest` de `@meltemi/diagrams-cli` en npm |

El sitio web, la documentación, el MCP alojado, la extensión del editor y los plugins de las
tiendas de agentes se actualizan solos, así que solo se nombran como al día.

Una pieza dentro de un paquete de Forge se actualiza con su paquete y nunca se ofrece por
separado. Una compilación desde el código (una carpeta `target/debug` o `target/release`) se
nombra y nunca se ofrece.

## Qué se envía

Una consulta hace como mucho dos peticiones, cada una un `GET` HTTPS sin autenticar a una
dirección pública:

```
https://github.com/askenaz-dev/meltemi/releases/latest/download/release-manifest.json
https://registry.npmjs.org/@meltemi/diagrams-cli/latest
```

La segunda solo se hace si `mdg` está instalado. Las dos pasan por el `curl` que trae tu sistema
(`System32\curl.exe` en Windows), con el agente de usuario que `curl` pone por defecto. Meltemi
no añade nada: ni la versión instalada, ni el nombre de la máquina, ni una cuenta, ni cabeceras
propias. GitHub y npm ven tu dirección IP, como en cualquier descarga.

Cuando eliges actualizar, los archivos salen de la misma release que nombró la consulta: el
archivo, su `SHA256SUMS` y, si está instalado `gh`, `attestation.sigstore.json`.

## Cuándo se consulta

- **El escritorio** consulta al abrir y mientras sigue abierto, como mucho una vez al día. Guarda la última respuesta en
  `updates.json`, en la carpeta de datos de Meltemi, y la compara con lo que está instalado
  ahora, así que el aviso no vuelve después de actualizar.
- **`meltemi update` y «Consultar ahora»** en Ajustes consultan siempre, porque lo pediste.
- **«Más tarde»** guarda el aviso. La barra de estado deja a mano **Versión nueva** mientras
  haya una que aplicar, y el aviso no vuelve a abrirse solo hasta que se publique otra.
- **Si no lo tocas**, el aviso se va al terminar su plazo como cualquier otro, y eso cuenta como
  «Más tarde». Mientras una actualización corre, y hasta que leas su resultado, se queda.

## Preparar el instalador al salir

Si instalaste el IDE con el MSI de Windows o el DMG de macOS, puedes activar
**Descargar y abrir el instalador del IDE al salir**. La opción viene desactivada.
Al cerrar la aplicación, si ya se detectó una versión nueva, Meltemi comprueba que
no queden sesiones activas, ediciones pendientes ni borradores. Sólo entonces descarga
y verifica el instalador del escritorio. Completa la instalación en la ventana del sistema.
Las copias integradas en Forge se actualizan con Forge.

## Apagarla

En **Ajustes › Actualizaciones**, desmarca **Buscar actualizaciones automáticamente al abrir**.
Esto también desactiva la preparación del instalador al salir.

Para todos los clientes a la vez, en tu `config.toml`:

```toml
[updates]
check = false
```

Con eso, el escritorio muestra el interruptor apagado y dice por qué. Una consulta que pides se
sigue haciendo.

Para usar un espejo, define `MELTEMI_BASE_URL` (la misma variable que leen los instaladores) y
`MELTEMI_NPM_REGISTRY`.

## Desde la terminal

```
meltemi update --check
meltemi update
meltemi update --yes
```

- `--check` lista cada pieza con su versión instalada y la última, y no cambia nada.
- Sin `--check`, lista, pregunta y aplica lo que Meltemi puede aplicar. Sin terminal necesita
  `--yes`.
- `--json` imprime el mismo informe como datos.

| Código de salida | Qué significa |
|---|---|
| `0` | todo está al día, o se aplicó todo lo que se pidió |
| `16` | `--check` encontró una versión más nueva |
| `13` | no se confirmó nada, o había sesiones vivas que frenaron el núcleo |
| `1` | una pieza no se pudo actualizar |

## Cómo se actualiza cada instalación

| Instalado con | Qué hace «Actualizar» |
|---|---|
| `install.ps1`, `install.sh` o el archivo del núcleo | reemplaza los binarios en su carpeta |
| El MSI | descarga y verifica el MSI, lo abre y cierra Meltemi |
| El DMG | descarga y verifica el DMG y lo abre; arrastra Meltemi a Aplicaciones |
| El deb | lo descarga y verifica, y muestra el comando `sudo apt install` |
| npm (`mdg`) | corre `npm install --global @meltemi/diagrams-cli@<versión>` |
| Homebrew, Scoop o winget | muestra el comando de ese gestor y no toca nada |
| Un paquete de Forge | nada por ahora: el paquete se actualiza entero |
| Cualquier otra cosa | muestra la página de releases |

Actualizar el núcleo detiene el daemon, y eso termina sus sesiones vivas. Meltemi las nombra y
espera tu confirmación; `--yes` no alcanza. Si reemplazar un binario falla a medias, los que ya
se habían reemplazado vuelven a su lugar.

## Cómo se verifican las descargas

- Cada archivo se compara con el `SHA256SUMS` de la release de la que salió antes de abrirse,
  instalarse o descomprimirse. Si no coincide, se borra y no se abre nada.
- Si está instalado `gh`, también se verifica la atestación de la release, sin necesidad de
  iniciar sesión en `gh`. Si no se verifica, el archivo se rechaza igual.
- El MSI y el DMG todavía no están firmados por Windows ni por Apple, así que el sistema puede
  advertir al abrirlos, como cuando los descargas tú. Consulta
  [Descargas y verificación](release.md).
