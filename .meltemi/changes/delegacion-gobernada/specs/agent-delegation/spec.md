# agent-delegation

## ADDED Requirements

### Requirement: Coordinador visible y explícito
El IDE SHALL ofrecer Lead Agent para un proyecto Git y la persona SHALL elegir
un perfil de Claude Code para coordinar trabajadores de Claude Code o de Codex.

#### Scenario: Se abre un Lead Agent
- **WHEN** la persona inicia el coordinador desde el IDE
- **THEN** la sesión abre el servidor MCP interno y el IDE muestra sus trabajadores

### Requirement: Trabajo aislado con atribución
Cada trabajador SHALL tener un worktree propio y SHALL usar el proxy de permisos
del IDE. Solo una persona SHALL decidir las peticiones que requieren aprobación.

#### Scenario: Delegación con otro proveedor
- **WHEN** el coordinador delega a un perfil de Codex
- **THEN** el daemon usa ese perfil en una calle propia y registra el resultado en el coordinador

### Requirement: Límites y detención
El daemon SHALL respetar las cotas de profundidad, concurrencia e intentos
configuradas por la persona. Por defecto aplica un nivel, dos trabajadores
simultáneos por coordinador y tres intentos por tarea. La persona SHALL poder solicitar la detención del trabajo.

#### Scenario: Se supera un límite
- **WHEN** el coordinador intenta superar una cota
- **THEN** el daemon rechaza el despacho e indica el límite

#### Scenario: Se solicita detener
- **WHEN** la persona solicita detener el Lead Agent
- **THEN** el daemon solicita detener el coordinador y respeta la elección de dejar terminar a sus trabajadores


### Requirement: Despacho vinculado a especificación

Un despacho MAY enlazar una tarea definida en el commit base. El daemon SHALL
conservar el cambio, identificador y requisitos declarados en el registro y
el commit de la tarea.

#### Scenario: Una tarea referencia el cambio

- **WHEN** el coordinador indica un cambio, tarea y requisitos válidos
- **THEN** se preservan las referencias al crear el commit sin marcar el checklist

### Requirement: Preparación local autorizada

El daemon SHALL mostrar la preparación declarada y SHALL requerir autorización
local del proyecto y commit antes de copiar archivos o ejecutar el comando.

#### Scenario: Se inspecciona un plan aún sin autorización

- **WHEN** un proyecto declara preparación y su commit no está autorizado
- **THEN** el despacho puede usar una calle limpia, sin ejecutar el plan

#### Scenario: El plan aprobado prepara el worktree

- **WHEN** la persona aprueba el comando y las rutas del commit exacto
- **THEN** la preparación termina antes del primer turno y sus etapas quedan registradas

### Requirement: Navegación del equipo

El escritorio y la TUI SHALL mostrar la jerarquía y permitir abrir las sesiones
de los trabajadores. La bandeja SHALL identificar al coordinador.

#### Scenario: La persona abre un trabajador desde el árbol

- **WHEN** la persona activa la fila del trabajador
- **THEN** la interfaz abre la sesión vinculada
