## ADDED Requirements

### Requirement: Continuidad entre conexión local y remota

Tras la ratificación de la enmienda fundacional, el cliente SHALL admitir LAN directa sin cuenta y acceso por internet habilitado explícitamente con cuenta Meltemi, sin VPN. En ambas rutas, SHALL verificar la identidad del equipo vinculado.

#### Scenario: Salir de casa durante un turno

- **WHEN** un teléfono autorizado cambia de la LAN a datos móviles con el acceso remoto activo
- **THEN** SHALL retomar la sesión del mismo equipo y SHALL recuperar su registro sin duplicar eventos

#### Scenario: Volver a casa con el servicio remoto caído

- **WHEN** el usuario vuelve a una LAN alcanzable con el servicio remoto caído
- **THEN** el teléfono SHALL recuperar la sesión por acceso local sin depender de la cuenta

#### Scenario: Conector solo

- **WHEN** el equipo sólo tiene el conector de presencia abierto
- **THEN** el daemon SHALL conservar su política aplicable cuando ningún cliente está conectado para decidir


## MODIFIED Requirements

### Requirement: Frontera honesta del acceso remoto

Tras la ratificación de la enmienda fundacional, el daemon SHALL conservar su socket local y SHALL atender acceso remoto sólo por el comando puente sobre SSH. El usuario MAY habilitar un conector independiente que abre conexiones salientes a un relé de Meltemi. El conector SHALL transportar únicamente el canal cifrado hacia el puente autorizado. El acceso local SHALL funcionar sin cuenta y la ruta por el relé SHALL exigir login y autorización de dispositivo por el anfitrión.

El usuario MAY configurar un aviso de espera opt-in a su propio endpoint. Un cliente conectado o proceso del usuario SHALL emitir sólo el hecho de que una decisión espera. El daemon SHALL permanecer sin tráfico de red. El servicio remoto SHALL publicar los metadatos y su plazo de conservación antes del piloto con cuentas reales.

#### Scenario: El relé sólo anuncia presencia

- **WHEN** el conector está activo y el equipo carece de clientes efectivos
- **THEN** el daemon SHALL aplicar su política de denegación tras la gracia vigente

#### Scenario: Aviso configurado

- **WHEN** un cliente conectado envía un aviso opt-in
- **THEN** el contenido SHALL indicar sólo la espera, sin proyecto, petición ni código
