# release-distribution Specification

## Purpose
TBD - created by archiving change distribucion-releases. Update Purpose after archive.
## Requirements

### Requirement: Versionado con política escrita
El proyecto SHALL versionar con SemVer pre-1.0 y versión única de workspace, con
una política escrita que defina qué constituye ruptura (contrato `proto/`,
gramática CLI, formato de artefactos). La versión SHALL escribirse igual en todo
archivo que la porte, y una divergencia MUST fallar la verificación nombrando
los archivos. Toda release SHALL originarse de un commit de la rama principal
que trae una versión sin release publicada, y de su pipeline; el tag de la
versión SHALL crearlo el pipeline sobre ese commit, y ningún tag empujado por
una persona SHALL disparar una publicación.

#### Scenario: Ruptura exige minor
- **WHEN** un release incluye un cambio de contrato definido como ruptura
- **THEN** la versión SHALL incrementar el minor pre-1.0
- **AND** el cambio SHALL constar en las notas del release

#### Scenario: Versión nueva en la rama principal publica
- **WHEN** la rama principal recibe un commit cuya versión no tiene release publicada
- **THEN** el pipeline SHALL correr los gates y publicar la release de esa versión sobre ese commit
- **AND** el tag de la versión SHALL haberlo creado el pipeline, apuntando a ese commit

#### Scenario: Push sin versión nueva no publica
- **WHEN** la rama principal recibe un commit cuya versión ya tiene release
- **THEN** ningún job que cree o publique una release SHALL ejecutarse

#### Scenario: Tag empujado a mano no publica
- **WHEN** una persona empuja un tag de versión
- **THEN** ningún pipeline SHALL publicar una release por ese tag

#### Scenario: Versión divergente entre portadores
- **IF** los archivos que portan la versión no dicen la misma
- **THEN** la verificación SHALL fallar nombrando los que divergen
- **AND** el pipeline SHALL NOT publicar

### Requirement: Pipeline de release con gates duros
El pipeline SHALL construir y probar en Windows, macOS y Linux con gates
obligatorios: suite completa, clippy sin warnings, formato, auditoría de
dependencias y presupuestos de rendimiento medidos (tamaño del binario de la TUI
y arranque); cualquier gate rojo MUST abortar el release sin publicar artefacto
alguno.

#### Scenario: Presupuesto excedido aborta
- **IF** el binario de la TUI supera su presupuesto en el gate
- **THEN** el release SHALL abortarse
- **AND** ningún artefacto SHALL publicarse

### Requirement: Artefactos firmados con custodia documentada
Cada artefacto publicado SHALL acompañarse de su checksum y de una firma
verificable emitida por el workflow que lo publicó, sin clave de firma de largo
plazo. La custodia documentada SHALL ser la del repositorio y la del workflow:
la documentación MUST declarar qué identidad firma, qué controles la protegen y
qué no puede garantizar, y MUST declarar que una cuenta con permiso de escritura
puede publicar una release que verifica. El ancla de confianza SHALL ser la
identidad del workflow firmante, y las instrucciones publicadas MUST NOT tomarla
de la página de release que autentica. MUST NOT existir clave privada de firma
de releases en el repositorio, en la integración continua ni en máquina alguna.
WHERE una release publicada resulte comprometida o defectuosa, el repudio SHALL
consistir en publicar la versión siguiente y declarar la anterior, con fecha, en
sus notas y en la documentación de releases.

#### Scenario: Verificación por el usuario
- **WHEN** un usuario descarga un binario de release
- **THEN** SHALL poder verificar checksum y firma con instrucciones publicadas
- **AND** la firma SHALL verificar contra la identidad del workflow que publicó la release

#### Scenario: Límite de la firma del workflow declarado
- **WHEN** la documentación describe la firma de las releases
- **THEN** SHALL declarar que una cuenta con permiso de escritura puede publicar una release que verifica
- **AND** SHALL nombrar los controles que protegen esa ruta

#### Scenario: Ninguna clave de firma que custodiar
- **WHEN** se inspeccionan el repositorio, los workflows y la documentación de releases
- **THEN** SHALL NOT encontrarse clave de firma de releases ni instrucciones para usar una

#### Scenario: Repudio de una release
- **IF** una release publicada resulta comprometida o defectuosa
- **THEN** el procedimiento documentado SHALL publicar la versión siguiente
- **AND** SHALL declarar la release repudiada, con fecha, en sus notas y en la documentación de releases

### Requirement: Instalador auditable
El proyecto SHALL ofrecer un instalador de una línea por plataforma cuyo script
sea corto, legible y con hash publicado, junto a instrucciones manuales
equivalentes; la instalación SHALL colocar `meltemi` y `meltemid` y crear el
alias `mel`. Cada script instalador SHALL publicarse además como artefacto de la
release, con su checksum dentro del `SHA256SUMS` que cubre la atestación de la
release y alcanzable por la URL de última release, de modo que cualquier
superficie pueda enlazarlo sin literal de versión; el script MUST NOT
hospedarse en ninguna otra ubicación, para que no exista un segundo hash que
verificar.

#### Scenario: Instalación con alias
- **WHEN** el instalador concluye
- **THEN** `meltemi`, `meltemid` y el alias `mel` SHALL quedar disponibles en el PATH del usuario

#### Scenario: Script instalador publicado y atestiguado
- **WHEN** se publica una release
- **THEN** cada script instalador SHALL constar como artefacto con su checksum en el `SHA256SUMS` que cubre la atestación
- **AND** SHALL ser alcanzable por la URL de última release sin literal de versión

### Requirement: Espacios de nombres reservados
Los crates `meltemi`, `meltemid` y `meltemi-proto` SHALL quedar publicados en el
registro de crates — el contrato real y placeholders honestos que apuntan al
repositorio — para asegurar el espacio de nombres del proyecto.

#### Scenario: Crates apuntan al proyecto
- **WHEN** alguien consulta los crates del proyecto
- **THEN** SHALL encontrar el contrato publicado y los placeholders con su referencia al repositorio

### Requirement: Instaladores de la GUI de escritorio
El pipeline de release SHALL producir instaladores de la GUI por plataforma —
MSI en Windows, DMG en macOS, paquete `.deb` en Linux — cubiertos por la misma
atestación y los mismos gates que el resto de los artefactos de la release.
Ningún artefacto publicado SHALL embeber un motor de navegador: el runtime de
webview del sistema se aprovecha, se bootstrapea o se declara como dependencia
del paquete, de modo que el instalador SHALL mantenerse por debajo de 15 MB en
toda plataforma, y el tamaño MUST verificarse como gate bloqueante del
pipeline. WHERE un formato de empaquetado sea autocontenido por construcción y
no permita declarar el motor como dependencia externa, el pipeline MUST NOT
publicarlo.

#### Scenario: Instalador atestiguado por plataforma
- **WHEN** el pipeline publica una release con GUI
- **THEN** cada plataforma SHALL recibir su instalador cubierto por la atestación de la release

#### Scenario: Presupuesto de tamaño como gate
- **WHEN** un build de release produce un instalador de GUI que excede 15 MB
- **THEN** el pipeline SHALL fallar el gate de tamaño

#### Scenario: Formato autocontenido no se publica
- **IF** un formato de empaquetado embebe el motor de navegador en el artefacto
- **THEN** el pipeline SHALL NOT producirlo ni publicarlo
- **AND** la documentación de descargas SHALL NOT nombrarlo

#### Scenario: El paquete declara el motor del sistema
- **WHEN** el pipeline produce el paquete de Linux
- **THEN** el paquete SHALL declarar el runtime de webview del sistema entre sus dependencias
- **AND** la instalación en una máquina sin ese runtime SHALL fallar nombrando lo que falta, en vez de instalar y no arrancar

### Requirement: Nombres de artefacto estables por plataforma
Cada artefacto publicado SHALL llevar un nombre estable por plataforma y libre
de versión, de modo que la URL de descarga de la release más reciente resuelva
siempre al artefacto correcto sin que ningún consumidor tenga que conocer la
versión. WHERE la herramienta de empaquetado emita un nombre con la versión
incrustada —como los instaladores del cliente de escritorio—, el pipeline MUST
normalizarlo al esquema estable antes de publicarlo, y el checksum publicado
SHALL corresponder al nombre normalizado.

#### Scenario: Instalador de escritorio normalizado antes de publicar
- **WHEN** el empaquetado produce un instalador con la versión en su nombre
- **THEN** el pipeline SHALL renombrarlo al nombre estable de su plataforma
- **AND** el `SHA256SUMS` publicado SHALL registrar ese nombre estable

#### Scenario: Descarga sin conocer la versión
- **WHEN** un consumidor pide el artefacto de una plataforma por la URL de última release
- **THEN** SHALL recibir el artefacto de la release publicada más reciente

### Requirement: Builds de integración descargables sin crear release
El pipeline SHALL producir, en cada avance de la rama principal, los mismos
artefactos por plataforma que produce el camino de release, y SHALL dejarlos
descargables desde la página de la ejecución que los construyó. Esa ruta MUST
NOT crear, modificar ni publicar release alguna —tampoco borrador ni
prelanzamiento—, MUST NOT emitir firma ni atestación, y MUST NOT alterar la
resolución de la URL de última release. El camino que crea y publica releases
SHALL abrirse únicamente cuando la rama principal recibe una versión sin release
publicada, y la ruta de integración SHALL vivir en su propio workflow, sin el
permiso de escritura que crear una release exige, de modo que cambiar su
cadencia no exija reestructurar el pipeline de release.

#### Scenario: Push a main deja el build descargable
- **WHEN** la rama principal avanza
- **THEN** el pipeline SHALL construir los artefactos por plataforma del camino de release
- **AND** SHALL publicarlos como artefactos de la ejecución, descargables desde su página

#### Scenario: El build de integración no crea release
- **WHEN** la ruta de integración termina de construir
- **THEN** SHALL NOT haberse creado ni modificado release alguna, ni borrador ni prelanzamiento
- **AND** SHALL NOT haberse emitido firma ni atestación sobre esos artefactos

#### Scenario: La última release publicada sigue resolviendo
- **WHEN** un consumidor pide un artefacto por la URL de última release tras una ejecución de integración
- **THEN** SHALL recibir el artefacto de la última release publicada, no el de la ejecución

#### Scenario: La ruta de integración no puede publicar
- **WHEN** se inspecciona el workflow de la ruta de integración
- **THEN** SHALL carecer del permiso de escritura que crear o publicar una release exige

### Requirement: Identidad y caducidad de los artefactos de integración
Cada artefacto de una ejecución de integración SHALL nombrarse de modo que se
distinga de un artefacto de release sin abrirlo: el nombre MUST declarar su
condición de build sin firmar y MUST identificar el commit que lo produjo. Los
archivos contenidos SHALL conservar los nombres estables y libres de versión del
camino de release, para que la ruta ensaye también el paso de normalización de
nombres. La retención de estos artefactos MUST estar acotada y declarada en el
propio pipeline.

#### Scenario: Nombre del artefacto declara commit y build
- **WHEN** la ruta de integración sube su artefacto
- **THEN** el nombre SHALL declarar que es un build sin firmar
- **AND** SHALL identificar el commit que lo produjo
- **AND** los archivos contenidos SHALL llevar los nombres estables por plataforma

#### Scenario: Retención acotada y declarada
- **WHEN** el pipeline sube un artefacto de integración
- **THEN** SHALL declarar explícitamente su plazo de retención
- **AND** ese plazo SHALL ser acotado, no indefinido

### Requirement: Presupuestos de tamaño en toda ruta que empaquete
Los presupuestos de tamaño MUST aplicarse en cualquier ruta del pipeline que
empaquete artefactos, publique o no. WHERE una ruta produzca binarios,
adaptadores empaquetados o instaladores de escritorio, el pipeline SHALL medirlos
contra los mismos límites que el camino de release y MUST fallar el job cuando
alguno los exceda. Los límites SHALL ser los mismos valores en todas las rutas,
para que ninguna medición dependa de qué archivo la ejecute.

#### Scenario: Presupuesto excedido falla el build de integración
- **IF** una ruta que no publica produce un artefacto que excede su presupuesto de tamaño
- **THEN** el job SHALL fallar
- **AND** el exceso SHALL quedar registrado con el tamaño medido y el límite aplicado

### Requirement: Ausencia de firma declarada donde se descarga
Un artefacto que no lleva firma ni atestación SHALL declararlo donde el humano
lo descarga, y no únicamente en la documentación. La declaración MUST decir qué
garantías no acompañan al artefacto y MUST remitir a la release publicada como
la vía de instalación, y SHALL NOT presentar checksums no firmados como
verificación de origen.

#### Scenario: Aviso de build sin firmar donde se descarga
- **WHEN** la ruta de integración termina
- **THEN** la página de la ejecución SHALL declarar que sus artefactos no están firmados ni atestiguados
- **AND** SHALL remitir a la release publicada como vía de instalación

#### Scenario: El artefacto lleva su propio aviso
- **WHEN** alguien descarga y abre un artefacto de integración
- **THEN** SHALL encontrar junto a los binarios la declaración de que no está firmado
- **AND** los checksums que acompañen al artefacto SHALL NOT presentarse como verificación de origen

### Requirement: Procedencia verificable de la release
Cada release publicada SHALL llevar una atestación de build, emitida por el
workflow que la publicó, que ligue los artefactos publicados al repositorio, al
commit y al workflow de origen, y el bundle de esa atestación SHALL publicarse
como artefacto de la misma release. La verificación MUST poder hacerse con un
comando publicado, con red y sin ella. La documentación MUST declarar con
precisión qué cubre la atestación: WHERE la atestación se emita en un job que
solo agrega artefactos ya construidos, la documentación SHALL decir que
atestigua esa agregación y no cada paso de construcción. WHERE la atestación se
registre en un log de transparencia público, la documentación SHALL declararlo
y SHALL distinguirlo de telemetría.

#### Scenario: Procedencia publicada con la release
- **WHEN** el pipeline publica una release
- **THEN** los artefactos publicados SHALL quedar cubiertos por una atestación del workflow que los publicó
- **AND** el bundle de esa atestación SHALL constar entre los artefactos de la release

#### Scenario: Verificación sin red con el bundle publicado
- **WHEN** un usuario sin red verifica un artefacto con el bundle publicado y una raíz de confianza descargada antes
- **THEN** la verificación SHALL ser posible con el comando publicado en la documentación

#### Scenario: Alcance de la atestación declarado sin exagerar
- **WHEN** la documentación describe la atestación
- **THEN** SHALL decir qué job la emite y qué cubre realmente
- **AND** SHALL NOT afirmar una cobertura de construcción que la atestación no tiene

#### Scenario: Registro público de la atestación declarado
- **WHEN** la atestación se registra en un log de transparencia público
- **THEN** la documentación SHALL declararlo, con qué queda registrado
- **AND** SHALL distinguirlo de telemetría: es metadato de build, nunca dato de usuario

### Requirement: Publicación idempotente y compatible con releases inmutables
El pipeline SHALL reunir todos los artefactos de una release, el bundle de su
atestación incluido, antes de publicarla, y MUST NOT adjuntar nada a una release
ya publicada. Una re-ejecución tras un fallo parcial SHALL completar lo que
falte y saltar lo ya publicado, sin crear una segunda release. Todo paso que
deba seguir a la publicación SHALL correr dentro del mismo pipeline, en
dependencia de la publicación, y MUST NOT depender de eventos que una
publicación hecha por el propio pipeline no dispara. WHERE exista en
`CHANGELOG.md` una sección de la versión publicada, las notas de la release
SHALL ser esa sección.

#### Scenario: Re-ejecución tras fallo parcial termina lo que falta
- **IF** una ejecución falla después de crear la release y antes de publicarla
- **THEN** volver a ejecutarla SHALL subir los artefactos que falten y publicar la release
- **AND** SHALL NOT crear una segunda release

#### Scenario: Nada se adjunta tras publicar
- **WHEN** el pipeline publica una release
- **THEN** todos sus artefactos, el bundle de la atestación incluido, SHALL estar ya adjuntos

#### Scenario: Notas desde el changelog
- **WHEN** `CHANGELOG.md` tiene una sección de la versión que se publica
- **THEN** las notas de la release SHALL ser esa sección

### Requirement: Controles estructurales del camino sin paso humano
WHILE la publicación de una release no exija la intervención de una persona, el
repositorio SHALL sostener controles estructurales declarados en código: toda
acción de terceros de los workflows MUST pinearse por commit completo; todo
workflow SHALL declarar permisos mínimos y solo los jobs que publican SHALL
elevar los suyos, con una única excepción: el job que relanza trabajos que
ninguna máquina tomó SHALL poder elevar el permiso de escribir ejecuciones, y
MUST NOT elevar ningún otro permiso de escritura, leer secretos ni correr en un
entorno; los jobs que publican o usan credenciales de publicación SHALL correr
en un entorno restringido a la rama principal; el pipeline MUST rehusar
publicar un commit no alcanzable desde la rama principal, una versión que ya
tenga tag o una versión no mayor que la mayor publicada; los tags de versión
MUST NOT poder moverse ni borrarse; y la rama principal MUST NOT poder
reescribirse ni borrarse.

#### Scenario: Acción sin pinear rechazada
- **IF** un workflow referencia una acción por tag o por rama
- **THEN** la verificación SHALL fallar nombrando el workflow y la acción

#### Scenario: Workflow sin permisos declarados rechazado
- **IF** un workflow no declara sus permisos
- **THEN** la verificación SHALL fallar nombrando el workflow

#### Scenario: Versión ya publicada no se republica
- **IF** la versión del commit ya tiene tag
- **THEN** el pipeline SHALL NOT publicar

#### Scenario: Versión menor no se publica
- **IF** la versión del commit no es mayor que la mayor ya publicada
- **THEN** el pipeline SHALL NOT publicar

#### Scenario: Commit fuera de la rama principal no se publica
- **IF** el commit no es alcanzable desde la rama principal
- **THEN** el pipeline SHALL NOT publicar

#### Scenario: Credenciales solo en el entorno de publicación
- **WHEN** un job usa una credencial de publicación
- **THEN** SHALL correr en el entorno restringido a la rama principal

#### Scenario: El job que relanza solo puede relanzar
- **WHEN** se inspecciona el job que relanza trabajos que ninguna máquina tomó
- **THEN** su único permiso de escritura SHALL ser el de escribir ejecuciones
- **AND** SHALL NOT nombrar ningún secreto ni correr en ningún entorno
- **AND** SHALL NOT lanzar, cancelar ni borrar ninguna ejecución: solo relanzar los trabajos fallidos de la que examina

### Requirement: Aviso a la web al publicar
El pipeline SHALL disparar el despliegue del sitio del producto, que vive en su
propio repositorio, después de publicar una release y nunca antes. La
credencial del aviso MUST limitarse a lanzar workflows de ese repositorio y MUST
NOT permitir escribir su contenido. El aviso SHALL NOT llevar datos de la
release: el sitio SHALL leer la release publicada de su fuente. IF el aviso
falla, THEN la release publicada MUST permanecer intacta y el aviso SHALL poder
repetirse por sí solo.

#### Scenario: La web se redespliega tras publicar
- **WHEN** la publicación de una release termina
- **THEN** el pipeline SHALL disparar el despliegue del sitio
- **AND** el disparo SHALL ocurrir después de la publicación

#### Scenario: Sin publicación no hay aviso
- **IF** el pipeline no publica una release
- **THEN** SHALL NOT disparar el despliegue del sitio

#### Scenario: Aviso fallido no deshace la release
- **IF** el disparo del despliegue falla
- **THEN** la release SHALL seguir publicada e intacta
- **AND** el aviso SHALL poder repetirse sin repetir la publicación

#### Scenario: El aviso no lleva datos
- **WHEN** el pipeline dispara el despliegue del sitio
- **THEN** el disparo SHALL NOT transportar versión, notas ni artefactos

### Requirement: Changelog por release generado del archivo
La herramienta de release SHALL escribir en `CHANGELOG.md` la sección de una
versión con cada change archivada que ninguna otra sección lista, cada una con
su nombre y la frase que la resume tomada de su propuesta, y opcionalmente solo
las archivadas hasta una fecha, que SHALL ser la fecha de la sección. La
sección SHALL titularse con la versión en el formato que lee la extracción de
notas de la release, y escribir dos veces la misma versión SHALL dar el mismo
archivo. La documentación de releases SHALL declarar que cada release lista
las changes que archiva y la cadencia: una release al cerrar cada tanda, y
nunca más de un mes sin release mientras la rama principal avance.

#### Scenario: Cada release lista las changes que archiva
- **WHEN** se escribe la sección de una versión
- **THEN** SHALL listar cada change archivada que ninguna sección anterior lista
- **AND** SHALL NOT repetir una que ya figura en otra

#### Scenario: Las notas de la release salen de esa sección
- **WHEN** se piden las notas de una versión cuya sección se escribió
- **THEN** la extracción SHALL devolver esa sección

### Requirement: El escritorio de Windows también se publica sin instalador

Cada release SHALL publicar, además del MSI, el ejecutable del escritorio de
Windows sin instalador en `meltemi-desktop-Windows.zip`, cubierto por el mismo
`SHA256SUMS` y la misma atestación que el resto, para que un paquete pueda
construirse a partir de releases publicadas. La publicación SHALL fallar si
falta, como con cualquier otro artefacto requerido. Como no es un instalador, NO
SHALL contar en el presupuesto de los instaladores, y la documentación de
descargas NO SHALL ofrecerlo como forma de instalar el escritorio.

#### Scenario: El zip está en la release, atestiguado

- **WHEN** el pipeline publica una release
- **THEN** SHALL incluir `meltemi-desktop-Windows.zip` con `meltemi-desktop.exe`
- **AND** el `SHA256SUMS` publicado SHALL registrarlo

#### Scenario: Sin el zip no se publica

- **IF** el empaquetado de Windows no produce el zip
- **THEN** la publicación SHALL fallar por artefacto requerido ausente

### Requirement: El estado de cada capacidad viaja con la release
El estado de cada capacidad que el producto declara SHALL vivir en un archivo
versionado del repositorio, con su nombre y su nota en inglés y en español, los
assets de release que la entregan y las changes que cierran lo que le falta, y
la verificación SHALL atarlo a los hechos. Una capacidad publicada MUST tener
cada uno de sus assets producido por el pipeline de release. Una capacidad en
desarrollo MUST nombrar al menos una change abierta. Una capacidad que todavía
no existe MUST NOT tener archivada ninguna de sus changes ni publicar un asset.
Cada release SHALL publicar ese estado como un asset de nombre estable, dentro
del `SHA256SUMS` que cubre su atestación, y SHALL declarar como firmado con
firma de plataforma solo lo que el pipeline verificó.

#### Scenario: Publicada exige su artefacto
- **IF** una capacidad dice estar publicada y el pipeline de release no produce uno de sus assets
- **THEN** la verificación SHALL fallar nombrando la capacidad y el asset

#### Scenario: En desarrollo nombra su change abierta
- **IF** una capacidad dice estar en desarrollo y ninguna de sus changes está abierta
- **THEN** la verificación SHALL fallar nombrando la capacidad

#### Scenario: Todavía no con su change archivada falla
- **IF** una capacidad dice que todavía no existe y una de sus changes está archivada o uno de sus assets se publica
- **THEN** la verificación SHALL fallar nombrando la capacidad y la change o el asset

#### Scenario: Un texto en un solo idioma falla
- **IF** una capacidad no tiene nombre y nota en inglés y en español
- **THEN** la verificación SHALL fallar nombrando la capacidad y el idioma que falta

#### Scenario: La release publica el estado atestado
- **WHEN** el pipeline publica una release
- **THEN** el estado de las capacidades SHALL constar como un asset de nombre estable en esa release
- **AND** su checksum SHALL estar en el `SHA256SUMS` que cubre la atestación

#### Scenario: Sin firma verificada no se declara firmado
- **WHEN** el pipeline genera el estado sin haber verificado una firma de plataforma
- **THEN** cada asset SHALL declararse sin firma de plataforma

### Requirement: Un trabajo que ninguna máquina tomó se relanza solo, con límite
WHEN una ejecución de un flujo del repositorio sobre la rama principal termina
fallida y la única causa es que ninguna máquina tomó alguno de sus trabajos, el
pipeline SHALL relanzar los trabajos fallidos de esa misma ejecución, sobre el
mismo commit y sin cambiar lo que ejecuta. Un trabajo SHALL contar como no
tomado solo si no ejecutó ningún paso, no tiene máquina asignada y la
plataforma lo declara en las anotaciones del propio trabajo; ante cualquier
duda el pipeline MUST NOT relanzar. El pipeline MUST NOT relanzar un trabajo
que ejecutó algún paso: SHALL relanzar una ejecución solo si todo otro trabajo
suyo terminó con éxito o fue omitido. MUST NOT relanzar una ejecución
cancelada, ni una ejecución de otra rama o de otro repositorio. WHERE relanzar
una ejecución cancelaría otra más nueva de su misma rama, el pipeline SHALL
relanzarla solo mientras su commit siga siendo la punta de la rama principal.
Los relanzamientos SHALL tener un máximo y unas esperas declarados
en el propio pipeline, y los relanzamientos hechos por una persona SHALL contar
en ese máximo. Cada decisión SHALL quedar escrita en la ejecución que la tomó,
con la ejecución examinada, el intento, los trabajos sin máquina y la razón.
IF el máximo se agota, THEN el pipeline SHALL fallar nombrando la ejecución y
declarando que la publicación de ese commit espera. El relanzamiento MUST NOT
abrir un camino nuevo a publicar: MUST NOT lanzar un flujo que no existiera,
MUST NOT leer secretos y MUST NOT correr en un entorno de publicación o de
firma.

#### Scenario: Un trabajo sin máquina se relanza
- **WHEN** el CI de un push a la rama principal termina fallido y su único trabajo no exitoso no ejecutó ningún paso, no tiene máquina y lleva la anotación de la plataforma que lo declara no tomado
- **THEN** el pipeline SHALL relanzar los trabajos fallidos de esa ejecución
- **AND** el relanzamiento SHALL correr sobre el mismo commit

#### Scenario: Un trabajo que ejecutó un paso no se relanza
- **IF** el trabajo no exitoso ejecutó al menos un paso
- **THEN** el pipeline SHALL NOT relanzar la ejecución
- **AND** SHALL dejar escrita la razón

#### Scenario: Un fallo real junto a un trabajo sin máquina no se relanza
- **IF** en la misma ejecución un trabajo no fue tomado y otro no terminó con éxito ni fue omitido
- **THEN** el pipeline SHALL NOT relanzar la ejecución
- **AND** SHALL nombrar el trabajo que no pasó

#### Scenario: Un build que ya no es el último no se relanza
- **IF** la ejecución es de un flujo que cancela la ejecución en curso de su rama y su commit ya no es la punta de la rama principal
- **THEN** el pipeline SHALL NOT relanzarla

#### Scenario: Una ejecución cancelada no se relanza
- **IF** la ejecución terminó cancelada, por una persona o por una ejecución más nueva
- **THEN** el pipeline SHALL NOT relanzarla

#### Scenario: Sin la declaración de la plataforma no se relanza
- **IF** un trabajo no ejecutó pasos ni tiene máquina, pero ninguna anotación suya lo declara no tomado
- **THEN** el pipeline SHALL NOT relanzar la ejecución

#### Scenario: Otra rama u otro repositorio no se relanzan
- **IF** la ejecución no es de la rama principal o procede de un fork
- **THEN** el pipeline SHALL NOT relanzarla

#### Scenario: El máximo agotado se declara
- **IF** la ejecución ya gastó el máximo de relanzamientos declarado
- **THEN** el pipeline SHALL NOT relanzarla
- **AND** SHALL fallar nombrando la ejecución y declarando que la publicación de ese commit espera

#### Scenario: Un relanzamiento hecho por una persona cuenta
- **WHEN** una persona relanzó la ejecución entre dos intentos automáticos
- **THEN** ese relanzamiento SHALL contar en el máximo

#### Scenario: Si alguien ya la relanzó no se relanza otra vez
- **IF** al terminar la espera la ejecución ya no está terminada o su intento cambió
- **THEN** el pipeline SHALL NOT relanzarla

#### Scenario: La publicación sigue al relanzamiento que termina en verde
- **WHEN** el CI relanzado de un push a la rama principal termina con éxito
- **THEN** la publicación de ese commit SHALL correr con los mismos controles que tras un primer intento con éxito
- **AND** SHALL reservar o reutilizar una sola versión para ese commit

#### Scenario: Cada decisión queda escrita
- **WHEN** el pipeline examina una ejecución fallida de la rama principal
- **THEN** SHALL dejar escrito cuál examinó, qué intento era, qué trabajos no tuvieron máquina y qué decidió

#### Scenario: El ensayo no relanza
- **WHEN** una persona lanza el examen a mano sobre una ejecución
- **THEN** el pipeline SHALL escribir qué haría
- **AND** SHALL NOT relanzar nada
- **AND** SHALL relanzar solo cuando se le pide de forma expresa, nunca por omisión
