// SPDX-License-Identifier: Apache-2.0

//! The command palette registry (design D7): every capability reachable by
//! typing, even before it has a dedicated key or view. This is the core-parity
//! catch-all: every client-invocable method of the daemon contract is declared
//! by exactly one entry's `methods` list, and the parity gate
//! (`tui/tests/parity.rs`, gui-tauri-paridad design D3) fails when a contract
//! method has no home here, in the GUI registry or in `docs/paridad-nucleo.md`.

use meltemi_proto::methods as m;

use crate::shell::messages::Lang;

/// One palette entry: a typeable command name, whether its interactive wiring
/// is still reserved (announced, never an error), and the contract methods it
/// gives a home to.
pub struct Entry {
    pub name: &'static str,
    pub reserved: bool,
    /// The client-invocable contract methods this entry exercises.
    pub methods: &'static [&'static str],
    desc_es: &'static str,
    desc_en: &'static str,
}

impl Entry {
    /// The localized description.
    #[must_use]
    pub fn desc(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Es => self.desc_es,
            Lang::En => self.desc_en,
        }
    }
}

/// The registry, mirroring the CLI grammar and the daemon capabilities.
/// Reserved verbs are listed so the palette announces them rather than erroring.
pub const ENTRIES: &[Entry] = &[
    Entry {
        name: "status",
        reserved: false,
        methods: &[m::STATUS],
        desc_es: "refrescar el estado del daemon",
        desc_en: "refresh daemon status",
    },
    Entry {
        name: "fleet",
        reserved: false,
        methods: &[m::FLEET_LIST],
        desc_es: "abrir la Flota y refrescar el catálogo",
        desc_en: "open the Fleet and refresh the catalog",
    },
    Entry {
        name: "project",
        reserved: false,
        methods: &[m::CONTEXT_PROJECT],
        desc_es: "regenerar el contexto proyectado (AGENTS.md, ...)",
        desc_en: "regenerate the projected context (AGENTS.md, ...)",
    },
    Entry {
        name: "sessions",
        reserved: false,
        methods: &[
            m::SESSION_LIST,
            m::SESSION_LOG,
            m::SESSION_CHANGES,
            m::SESSION_DIFF,
            m::SESSION_WATCH,
            // The same sessions, one entry per conversation
            // (conversacion-que-continua): their view arrives with its task
            // 4.4, and until then this is the home the parity gate asks for.
            m::CONVERSATION_LIST,
            m::CONVERSATION_LOG,
            m::CONVERSATION_WATCH,
            m::CONVERSATION_HANDOFF_REPORT,
            m::LEAD_STATUS,
            m::LEAD_STOP,
        ],
        desc_es: "ir a Sesiones (activas e históricas)",
        desc_en: "go to Sessions (active and historical)",
    },
    Entry {
        name: "session",
        reserved: true,
        methods: &[m::SESSION_START],
        desc_es: "sesión libre sobre el proyecto: sin change, sin spec, sin gate",
        desc_en: "a free session on the project: no change, no spec, no gate",
    },
    Entry {
        name: "lead",
        reserved: true,
        methods: &[m::LEAD_START, m::LEAD_LIST],
        desc_es: "iniciar o listar coordinadores mediante el CLI",
        desc_en: "launch or list coordinators through the CLI",
    },
    Entry {
        name: "lead setup",
        reserved: false,
        methods: &[m::WORKTREE_SETUP],
        desc_es: "revisar el plan; lead setup trust <huella> o lead setup revoke",
        desc_en: "inspect the plan; lead setup trust <fingerprint> or lead setup revoke",
    },
    Entry {
        name: "forge",
        reserved: true,
        methods: &[
            m::FORGE_PROFILES,
            m::FORGE_SESSION,
            m::FORGE_DRAWING,
            m::FORGE_CAPTURE,
        ],
        desc_es: "consultar perfiles y guardar o leer dibujos de la sesión con meltemi forge",
        desc_en: "inspect profiles and save or read session drawings with meltemi forge",
    },
    Entry {
        name: "permissions",
        reserved: false,
        methods: &[m::PERMISSION_PENDING, m::PERMISSION_DECIDE],
        desc_es: "abrir la bandeja de permisos",
        desc_en: "open the permission tray",
    },
    Entry {
        name: "cancel",
        reserved: false,
        methods: &[m::SESSION_CANCEL],
        desc_es: "cancelar la sesión activa (confirma)",
        desc_en: "cancel the active session (confirms)",
    },
    Entry {
        name: "shutdown",
        reserved: false,
        methods: &[m::SHUTDOWN],
        desc_es: "apagar el daemon (confirma)",
        desc_en: "shut down the daemon (confirms)",
    },
    Entry {
        name: "identity",
        reserved: false,
        methods: &[m::IDENTITY_STATUS],
        desc_es: "quién soy en mi malla, y qué equipos hay",
        desc_en: "who I am on my mesh, and which machines there are",
    },
    Entry {
        name: "identity-link",
        reserved: false,
        methods: &[m::IDENTITY_LINK],
        desc_es: "el gesto para enlazar este equipo (se imprime, no se ejecuta)",
        desc_en: "the gesture that links this machine (printed, never run)",
    },
    Entry {
        // No contract method: the machines are the client's own configuration and
        // the daemon does not know other machines exist, so these two contribute
        // nothing to the parity union (maquinas-remotas design D7).
        name: "machines",
        reserved: false,
        methods: &[],
        desc_es: "las máquinas que configuraste, y en cuál estás",
        desc_en: "the machines you configured, and which one you are on",
    },
    Entry {
        name: "machine",
        reserved: false,
        methods: &[],
        desc_es: "hablar con otra máquina: `machine <nombre>`",
        desc_en: "talk to another machine: `machine <name>`",
    },
    Entry {
        // Composed in the client over methods other entries already home
        // (`status`, `fleet/list`), so it adds nothing to the parity union
        // (meltemi-doctor design D1).
        name: "doctor",
        reserved: false,
        methods: &[],
        desc_es: "qué hay instalado, qué responde y qué falta, con qué hacer",
        desc_en: "what is installed, what answers and what is missing, with what to do",
    },
    Entry {
        // No contract method: the notice is the client's own doing and the daemon
        // takes no part in it, so this entry contributes nothing to the parity
        // union (aviso-de-espera-opt-in design D2).
        name: "notice-test",
        reserved: false,
        methods: &[],
        desc_es: "enviar un aviso de espera de prueba",
        desc_en: "send a test waiting notice",
    },
    Entry {
        // The client's own list: the daemon keeps no notices, so this entry
        // contributes nothing to the parity union (avisos-que-se-van D10).
        name: "notices",
        reserved: false,
        methods: &[],
        desc_es: "la lista de avisos (también `avisos`, o b)",
        desc_en: "the list of notices (also `avisos`, or b)",
    },
    Entry {
        name: "quit",
        reserved: false,
        methods: &[],
        desc_es: "salir de meltemi (confirma)",
        desc_en: "quit meltemi (confirms)",
    },
    Entry {
        name: "propose",
        reserved: true,
        methods: &[m::PROPOSE, m::SDD_PROPOSE],
        desc_es: "proponer un cambio (ciclo SDD)",
        desc_en: "propose a change (SDD cycle)",
    },
    Entry {
        name: "gate",
        reserved: true,
        methods: &[m::SDD_GATE],
        desc_es: "decidir una compuerta de autoría pendiente",
        desc_en: "decide a pending authoring gate",
    },
    Entry {
        name: "explore",
        reserved: false,
        methods: &[m::SDD_EXPLORE],
        desc_es: "deliberar con el agente sin escribir",
        desc_en: "deliberate with the agent without writing",
    },
    Entry {
        name: "constitution",
        reserved: false,
        methods: &[m::SDD_CONSTITUTION],
        desc_es: "crear/editar la constitución (gate)",
        desc_en: "create/edit the constitution (gate)",
    },
    Entry {
        name: "plan",
        reserved: false,
        methods: &[m::SDD_PLAN],
        desc_es: "secuenciar tareas de una change (gate)",
        desc_en: "sequence a change's tasks (gate)",
    },
    Entry {
        name: "review",
        reserved: true,
        methods: &[m::SDD_REVIEW, m::SDD_REVIEW_DECIDE],
        desc_es: "revisar los deltas de una change como checklist",
        desc_en: "review a change's deltas as a checklist",
    },
    Entry {
        name: "implement",
        reserved: true,
        methods: &[m::SDD_IMPLEMENT],
        desc_es: "desplegar al agente sobre tasks.md",
        desc_en: "deploy the agent over tasks.md",
    },
    Entry {
        name: "verify",
        reserved: true,
        methods: &[m::SDD_VERIFY, m::SDD_VERIFY_MARK],
        desc_es: "checklist de verificación por requisito",
        desc_en: "the per-requirement verification checklist",
    },
    Entry {
        name: "archive",
        reserved: true,
        methods: &[m::SDD_ARCHIVE],
        desc_es: "plegar deltas verificados en la verdad viva",
        desc_en: "fold verified deltas into the living truth",
    },
    Entry {
        name: "validate",
        reserved: true,
        methods: &[m::SDD_VALIDATE],
        desc_es: "validar una change o la verdad viva",
        desc_en: "validate a change or the living truth",
    },
    Entry {
        name: "projects",
        reserved: false,
        methods: &[m::PROJECT_LIST],
        desc_es: "proyectos conocidos; `projects <texto>` acota el ambito",
        desc_en: "known projects; `projects <text>` narrows the scope",
    },
    Entry {
        name: "link",
        reserved: false,
        methods: &[m::SUBSCRIPTION_LINK, m::SUBSCRIPTION_UNLINK],
        desc_es: "añadir una configuración: `link <agente> <nombre libre>`; `unlink <id>` la quita",
        desc_en: "add a configuration: `link <agent> <free name>`; `unlink <id>` removes it",
    },
    Entry {
        name: "rename",
        reserved: false,
        methods: &[m::SUBSCRIPTION_RENAME],
        desc_es: "cambiar el nombre de una configuración: rename <id> <nombre>",
        desc_en: "rename a configuration: rename <id> <name>",
    },
    Entry {
        name: "projects register",
        reserved: false,
        methods: &[m::PROJECT_REGISTER],
        desc_es: "dar de alta un proyecto tecleando su ruta",
        desc_en: "register a project by typing its path",
    },
    Entry {
        name: "projects forget",
        reserved: false,
        methods: &[m::PROJECT_FORGET],
        desc_es: "quitarlo del listado; no borra nada del disco",
        desc_en: "drop it from the listing; nothing on disk is deleted",
    },
    Entry {
        name: "usage",
        reserved: true,
        methods: &[m::ANALYTICS_USAGE],
        desc_es: "contabilidad local de consumo (lo medido y lo que el agente reporta)",
        desc_en: "local usage accounting (what is measured, and what the agent reports)",
    },
    Entry {
        name: "changes",
        reserved: true,
        methods: &[m::CHANGE_LIST],
        desc_es: "listar changes con su estado agregado",
        desc_en: "list changes with aggregated state",
    },
    Entry {
        name: "show",
        reserved: true,
        methods: &[m::CHANGE_SHOW],
        desc_es: "mostrar una change: artefactos y deltas",
        desc_en: "show a change: artifacts and deltas",
    },
    Entry {
        name: "specs",
        reserved: true,
        methods: &[m::SPEC_LIST, m::SPEC_SHOW],
        desc_es: "capacidades de la verdad viva",
        desc_en: "the living-truth capabilities",
    },
    Entry {
        name: "workspace",
        reserved: true,
        methods: &[m::CHANGE_WORKSPACE],
        desc_es: "el taller de una change: su rama y su worktree",
        desc_en: "a change's workshop: its branch and its worktree",
    },
    Entry {
        name: "land",
        reserved: true,
        methods: &[m::CHANGE_LAND],
        desc_es: "aterrizar el taller en la rama por defecto",
        desc_en: "land the workshop on the default branch",
    },
    Entry {
        name: "worktrees",
        reserved: true,
        methods: &[m::WORKTREE_LIST],
        desc_es: "listar los worktrees gestionados",
        desc_en: "list the managed worktrees",
    },
    Entry {
        name: "assign",
        reserved: true,
        methods: &[m::WORKTREE_ASSIGN],
        desc_es: "crear worktrees aislados por agente",
        desc_en: "create isolated per-agent worktrees",
    },
    Entry {
        name: "race",
        reserved: false,
        methods: &[m::WORKTREE_DIFF],
        desc_es: "tablero de la carrera: race <change> <tarea>",
        desc_en: "the race board: race <change> <task>",
    },
    Entry {
        name: "dispatch",
        reserved: true,
        methods: &[m::WORKTREE_DISPATCH],
        desc_es: "correr el turno de un competidor con su binario",
        desc_en: "run one competitor's turn with its own binary",
    },
    Entry {
        name: "apply-edit",
        reserved: true,
        methods: &[m::WORKTREE_APPLY_EDIT],
        desc_es: "aplicar una edición humana trazable vía el daemon",
        desc_en: "apply a traceable human edit through the daemon",
    },
    Entry {
        name: "merge",
        reserved: true,
        methods: &[m::WORKTREE_MERGE_FILE],
        desc_es: "aplicar un archivo entre worktrees (fusión asistida)",
        desc_en: "apply one file across worktrees (assisted merge)",
    },
    Entry {
        name: "worktree-remove",
        reserved: true,
        methods: &[m::WORKTREE_REMOVE],
        desc_es: "retirar un worktree gestionado",
        desc_en: "remove a managed worktree",
    },
    Entry {
        name: "checkpoints",
        reserved: true,
        methods: &[
            m::CHECKPOINT_LIST,
            m::CHECKPOINT_CREATE,
            m::CHECKPOINT_RECORD_OP,
        ],
        desc_es: "checkpoints pre-tarea (listar, crear, registrar op externa)",
        desc_en: "pre-task checkpoints (list, create, record external op)",
    },
    Entry {
        name: "revert",
        reserved: true,
        methods: &[m::CHECKPOINT_REVERT],
        desc_es: "revertir el worktree de una tarea a su checkpoint",
        desc_en: "revert a task's worktree to its checkpoint",
    },
    Entry {
        name: "commit",
        reserved: true,
        methods: &[m::COMMIT_TASK],
        desc_es: "el commit atómico por tarea con trazabilidad",
        desc_en: "the atomic per-task commit with traceability",
    },
    Entry {
        name: "direct",
        reserved: false,
        methods: &[m::SESSION_DIRECT],
        desc_es: "dirigir una instrucción a la sesión seleccionada",
        desc_en: "direct an instruction to the selected session",
    },
    Entry {
        name: "set-option",
        reserved: true,
        methods: &[m::SESSION_SET_CONFIG_OPTION],
        desc_es: "fijar una opción que el agente anunció, sin relanzar la sesión",
        desc_en: "set an option the agent announced, without relaunching the session",
    },
    Entry {
        name: "autonomy",
        reserved: true,
        methods: &[m::SESSION_SET_AUTONOMY],
        desc_es: "cambiar cuánto decide sola la sesión abierta (m en la sesión)",
        desc_en: "change how much the open session decides on its own (m in the session)",
    },
    Entry {
        name: "rules",
        reserved: true,
        methods: &[m::PERMISSION_RULES, m::PERMISSION_FORGET],
        desc_es: "las reglas que rigen una sesión, y retirar una (meltemi rules, forget)",
        desc_en: "the rules that reach a session, and taking one back (meltemi rules, forget)",
    },
    Entry {
        name: "project rules",
        reserved: false,
        methods: &[m::PERMISSION_PROJECT_RULES, m::PERMISSION_ACCEPT_RULES],
        desc_es: "reglas del proyecto: las que trae su archivo y aceptarlas en este equipo",
        desc_en: "the project's rules: what its file brings, and accepting them on this machine",
    },
    Entry {
        name: "harness",
        reserved: false,
        methods: &[m::HARNESS_EFFECTIVE],
        desc_es: "qué harness aplica y de qué capa viene cada pieza",
        desc_en: "which harness applies, and the layer each piece comes from",
    },
    Entry {
        name: "map",
        reserved: true,
        methods: &[m::REPO_MAP],
        desc_es: "árbol del repositorio honrando gitignore",
        desc_en: "repository tree honoring gitignore",
    },
];

/// The entries whose name contains the (case-insensitive) query.
#[must_use]
pub fn matches(query: &str) -> Vec<&'static Entry> {
    let q = query.trim().to_ascii_lowercase();
    ENTRIES
        .iter()
        .filter(|e| q.is_empty() || e.name.contains(&q))
        .collect()
}

/// The union of contract methods registered across all entries — the TUI side
/// of the core-parity matrix (gui-tauri-paridad design D3).
#[must_use]
pub fn registered_methods() -> std::collections::BTreeSet<&'static str> {
    ENTRIES
        .iter()
        .flat_map(|e| e.methods.iter().copied())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_lists_everything() {
        assert_eq!(matches("").len(), ENTRIES.len());
    }

    #[test]
    fn query_filters_by_substring() {
        let names: Vec<&str> = matches("re").iter().map(|e| e.name).collect();
        assert!(names.contains(&"review"));
        assert!(!names.contains(&"status"));
    }

    #[test]
    fn reserved_verbs_are_present_for_discovery() {
        // Core parity: reserved capabilities are reachable/announced, not errors.
        assert!(ENTRIES.iter().any(|e| e.name == "archive" && e.reserved));
    }

    // Scenario: El verbo deja de anunciarse como reservado
    #[test]
    fn the_direction_verb_is_no_longer_announced_as_reserved() {
        // The mark means "announced, not wired". `direct` is wired now, and a
        // verb that keeps the mark after it works is lying in the other
        // direction — the palette would tell the user not to bother.
        let entry = ENTRIES
            .iter()
            .find(|entry| entry.name == "direct")
            .expect("the direction verb is in the palette");
        assert!(!entry.reserved, "it is operative, and says so");
    }

    #[test]
    fn the_race_verb_is_no_longer_announced_as_reserved() {
        // Same rule as `direct`: the mark means "announced, not wired", and the
        // board is wired now. Its description carries the shape it needs,
        // because a verb that takes arguments and does not say so reads as
        // broken when typed bare.
        let entry = ENTRIES
            .iter()
            .find(|entry| entry.name == "race")
            .expect("the race verb is in the palette");
        assert!(!entry.reserved, "it is operative, and says so");
        assert!(
            entry.desc_es.contains("<change>") && entry.desc_en.contains("<change>"),
            "the description names the arguments in both languages"
        );
    }

    #[test]
    fn the_link_verb_is_no_longer_announced_as_reserved() {
        // Wired in vincular-suscripciones 5.1: announcing it reserved after it
        // works would tell the user not to bother.
        let entry = ENTRIES
            .iter()
            .find(|entry| entry.name == "link")
            .expect("the link verb is in the palette");
        assert!(!entry.reserved, "it is operative, and says so");
    }

    #[test]
    fn the_rename_verb_is_operative_and_has_a_home_of_its_own() {
        // Scenario: Renombrar desde la paleta conserva el identificador
        // Wired in flota-en-arbol 3.2: announcing it reserved after it works
        // would tell the person not to bother.
        let entry = ENTRIES
            .iter()
            .find(|entry| entry.name == "rename")
            .expect("the rename verb is in the palette");
        assert!(!entry.reserved, "it is operative, and says so");
        assert_eq!(entry.methods, [m::SUBSCRIPTION_RENAME]);
        assert!(
            entry.desc_es.contains("<id>") && entry.desc_en.contains("<id>"),
            "the description names the arguments in both languages"
        );
    }

    #[test]
    fn fleet_is_registered_as_an_operational_command() {
        // Obligación viva de tui-shell: todo método nuevo se registra.
        assert!(ENTRIES.iter().any(|e| e.name == "fleet" && !e.reserved));
    }

    #[test]
    fn the_free_session_and_registry_verbs_have_their_own_entries() {
        // Obligación viva de tui-shell: todo método nuevo se registra, y cada
        // uno en su propia entrada — `projects` conmuta el ámbito, que es otra
        // cosa que dar de alta o de baja un proyecto.
        for (name, method) in [
            ("session", m::SESSION_START),
            ("projects register", m::PROJECT_REGISTER),
            ("projects forget", m::PROJECT_FORGET),
        ] {
            let entry = ENTRIES
                .iter()
                .find(|entry| entry.name == name)
                .unwrap_or_else(|| panic!("`{name}` has a home in the palette"));
            assert_eq!(entry.methods, [method], "`{name}` declares its own method");
        }
        // The singular verb starts one session; the plural one lists them. Both
        // are typeable and the filter reaches both.
        let names: Vec<&str> = matches("session").iter().map(|e| e.name).collect();
        assert!(names.contains(&"session") && names.contains(&"sessions"));
    }

    #[test]
    fn every_entry_method_is_unique_to_one_entry() {
        // One home per method keeps the matrix unambiguous.
        let mut seen = std::collections::BTreeSet::new();
        for entry in ENTRIES {
            for method in entry.methods {
                assert!(seen.insert(*method), "method {method} declared twice");
            }
        }
    }
}
