# Diseño

- Leer la cola del daemon como una instantánea. Una lectura previa a una
  invalidación o notificación más reciente no puede reemplazarla. Ante error
  se conserva el contexto de la pantalla y se pide reintentar.
- Bloquear todas las acciones de una petición durante el envío. Verificar la
  vigencia y la opción antes de actuar, y reconciliar con el daemon al
  terminar. La resolución concurrente entre dispositivos pertenece al daemon.
- La acción de la tabla abre la bandeja filtrada por petición, o por sesión
  mientras se carga. El foco se mueve al encabezado de esa revisión.
- Mostrar el nombre del agente y el proyecto de la sesión informada por el
  daemon. Usar una etiqueta explícita cuando falta un dato. Las opciones
  persistentes conservan su etiqueta de alcance con menor énfasis visual.
- En Android se usan los cuatro destinos y los controles del producto.
  Se verifican etiquetas, zoom, objetivos de 48 píxeles CSS y ajuste de
  los controles de permiso a un ancho estrecho.
