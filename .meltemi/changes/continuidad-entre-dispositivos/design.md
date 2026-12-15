# Diseño

## Registro y estado

El registro paginado del daemon es la fuente del historial. Android reutiliza la función de cola del escritorio: una notificación indica que hay datos nuevos y una lectura por posición obtiene las líneas. Al recuperar SSH se renueva la suscripción y se vuelve a leer desde la última línea completa. Cada vista queda vinculada a proyecto, sesión y destino autenticado. Cambiar de equipo descarta la vista anterior. Al cambiar de ruta al mismo equipo se conserva la vista y el borrador.

Los estados de los permisos representan una consulta en curso, una cola confirmada o una consulta fallida. Mientras se registra una decisión se desactivan las alternativas de esa petición. Un error dispara una lectura de la cola. El daemon resuelve la competencia entre clientes.

## Vínculo y transporte

El identificador del equipo deriva de su clave pública y se mantiene entre LAN y relé. Android comprueba la misma clave SSH en ambas rutas. En el piloto se copia la clave pública del teléfono al IDE y se pega en Android la invitación que genera el IDE. El IDE abre el puente SSH en una interfaz IPv4 privada elegida por la persona. Fuera de la LAN, Android y el IDE abren conexiones salientes al relé. El relé transporta el flujo SSH cifrado. El IDE acepta exclusivamente el puente al daemon local y la clave autorizada. El conector a la espera de un teléfono no cuenta como un cliente habilitado para decidir.

Identity solicita aprobación en el navegador y liga el canje de la autorización a un desafío S256. Emite credenciales con caducidad de siete días y revocación por dispositivo. Android las guarda en el almacén cifrado de la app. En el piloto, el IDE las conserva en memoria durante su ejecución. El relé requiere que ambos extremos pertenezcan a la misma cuenta. Revocar el vínculo en el IDE cierra el listener y los canales activos. Las credenciales revocadas en Identity se detectan desde el relé en su siguiente comprobación periódica. Los eventos, permisos y borradores de trabajo permanecen en sus equipos.

## Enmienda ratificada

La enmienda de Constitución §3 y del Rumbo fue ratificada el 11 de diciembre de 2026. El daemon conserva el socket local, la denegación sin cliente y la aprobación explícita. La cuenta se emplea en la ruta de internet. El inventario público de metadatos y retención previsto por §9 debe acompañar el piloto externo.

## Entrega

Los clientes ordinarios ofrecen LAN y SSH. La ruta de relé aparece únicamente en compilaciones que declaran el origen Identity del piloto mediante `MELTEMI_REMOTE_ORIGIN`.

Primero construir la continuidad sobre el SSH actual, que ya está distribuido. Probar el relé con un equipo y un teléfono de laboratorio antes de integrar el login en producción. El piloto define disponibilidad, coste, revocación activa y la gestión de macOS dormido. El proceso remoto y los proveedores de agentes conservan autenticación independiente.
