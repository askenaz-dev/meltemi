# Diseño

## Registro y estado

El registro paginado del daemon es la fuente del historial. Android reutiliza la función de cola del escritorio: una notificación indica que hay datos nuevos y una lectura por posición obtiene las líneas. Al recuperar SSH se renueva la suscripción y se vuelve a leer desde la última línea completa. Cada vista queda vinculada a proyecto, sesión y destino autenticado. Cambiar de equipo descarta la vista anterior. Al cambiar de ruta al mismo equipo se conserva la vista y el borrador.

Los estados de los permisos representan una consulta en curso, una cola confirmada o una consulta fallida. Mientras se registra una decisión se desactivan las alternativas de esa petición. Un error dispara una lectura de la cola. El daemon resuelve la competencia entre clientes.

## Vínculo y transporte

El identificador del equipo se mantiene entre LAN y relé. Android comprueba la misma huella SSH en ambas rutas. El QR guía la elección de destino; la clave pública que presenta el teléfono se autoriza de forma explícita en el equipo. En LAN se usa el SSH existente. Fuera de la LAN, el teléfono y un conector activado por la persona en el escritorio llegan al relé por conexiones salientes. El mismo SSH cruza el relé como flujo cifrado. El conector se limita al puente del equipo vinculado y su presencia no cuenta como un cliente habilitado para decidir.

Identity proporciona login nativo por navegador y PKCE, más credenciales revocables por dispositivo. La cuenta autoriza el relé; el equipo establece qué dispositivos pueden llegar a su puente. La revocación cierra los canales activos. Los eventos, permisos y borradores de trabajo permanecen en sus equipos.

## Enmienda propuesta

Constitución §3: mantener el socket local, la denegación sin cliente y la aprobación explícita. Añadir que el usuario puede habilitar un conector independiente que abre una conexión saliente al relé de Meltemi y transporta únicamente acceso autenticado y cifrado hasta su equipo. Mantener el acceso LAN independiente de la cuenta. Ajustar el rumbo y remote-access y mobile-companion para expresar esa excepción y usar identidad sólo en la ruta de internet. Aplicar §9 con un inventario público de metadatos y retención antes del piloto externo. El texto fundacional permanece pendiente de ratificación formal en el historial de la propuesta.

## Entrega

Primero construir la continuidad sobre el SSH actual, que ya está distribuido. Probar el relé con un equipo y un teléfono de laboratorio antes de integrar el login en producción. El piloto define disponibilidad, coste, revocación activa y la gestión de macOS dormido. El proceso remoto y los proveedores de agentes conservan autenticación independiente.
