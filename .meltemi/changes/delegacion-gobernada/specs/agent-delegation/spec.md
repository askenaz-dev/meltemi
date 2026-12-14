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
El daemon SHALL limitar la delegación a un nivel, dos trabajadores simultáneos
y tres intentos por tarea. La persona SHALL poder solicitar la detención del trabajo.

#### Scenario: Se supera un límite
- **WHEN** el coordinador intenta superar una cota
- **THEN** el daemon rechaza el despacho e indica el límite

#### Scenario: Se solicita detener
- **WHEN** la persona solicita detener el Lead Agent
- **THEN** el daemon solicita detener sus trabajadores y el coordinador
