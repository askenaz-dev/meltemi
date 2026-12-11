# Texto para ratificación

## Constitución §3

El daemon escucha en un socket local con permisos exclusivos del usuario. Los clientes remotos acceden al puente por SSH autenticado y cifrado. La ruta directa en la red local funciona sin cuenta Meltemi. El usuario puede habilitar un conector en su equipo para transportar un canal SSH mediante un relé de Meltemi. El conector inicia conexiones salientes y el equipo autoriza cada dispositivo expresamente. Sin cliente efectivo conectado se deniegan las peticiones según la gracia vigente. Los agentes operan en worktrees aislados. Las acciones con efectos externos irreversibles requieren aprobación explícita incluso en modo autónomo.

## Rumbo de producto y tecnología

El agente y el registro de trabajo viven en el equipo del usuario. Meltemi ofrece un servicio optativo de conexión para continuar el trabajo desde otra red. La cuenta habilita esa ruta. El trabajo sigue disponible en LAN aunque la cuenta o el relé estén fuera de servicio. El conector y el relé carecen de acceso al contenido descifrado y a las credenciales de los agentes.

## Estado

Plan v3 autorizado para implementación el 11 de diciembre de 2026. Se propone este texto para registrar la ratificación fundacional exigida por Governance. El desarrollo y las pruebas de continuidad locales se ejecutan sobre los contratos vigentes.
