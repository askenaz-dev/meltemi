// SPDX-License-Identifier: Apache-2.0

//! The message table (design D4, constitution §11): every visible string is
//! routed through here in Spanish and English, so no user-facing text is
//! hardcoded at a call site.

/// A user-interface language. Spanish and English are the first two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Es,
    En,
}

impl Lang {
    /// Resolves the UI language from a `LANG`-style locale (defaulting to
    /// Spanish, the project's primary artifact language).
    #[must_use]
    pub fn from_locale(locale: Option<&str>) -> Lang {
        match locale {
            Some(l) if l.to_ascii_lowercase().starts_with("en") => Lang::En,
            _ => Lang::Es,
        }
    }
}

/// A visible message key. Every variant has a Spanish and an English form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Msg {
    Tagline,
    Connecting,
    Unreachable,
    NoSessions,
    NoProject,
    NoPermissions,
    NoAgents,
    FleetLoading,
    BucketDecision,
    BucketInstruction,
    BucketWorking,
    BucketStopped,
    HarnessTitle,
    HarnessNone,
    HarnessGlobalOnly,
    HarnessReadOnly,
    HarnessCovered,
    HarnessUnknownAgent,
    HarnessNotApplied,
    HarnessLayerUser,
    HarnessLayerUserAgent,
    HarnessLayerProject,
    HarnessLayerProjectAgent,
    IdentityTitle,
    IdentityWhose,
    IdentityNotConfigured,
    IdentityClientMissing,
    IdentityNotLinked,
    IdentityThisMachine,
    IdentityOnline,
    IdentityOffline,
    IdentityLastSeen,
    IdentityGestureHint,
    MachinesTitle,
    DoctorTitle,
    MachinesNone,
    MachinesHere,
    MachinesElsewhere,
    RaceLoading,
    RaceEmpty,
    RaceUnknown,
    RaceCommitted,
    RaceUncommitted,
    RaceLaneHint,
    FleetByoHint,
    TrayHint,
    AutonomyTitle,
    AutonomyHint,
    AutonomyChanged,
    RuleNotSaved,
    NoRuleToMake,
    HintKeys,
    HintExitField,
    QuitConfirm,
    HelpTitle,
    PaletteTitle,
    OnboardingTitle,
    OnboardingBody,
    DisconnectBanner,
    SizeFloor,
    DirectTitle,
    DirectHint,
    LinkTitle,
    LinkHint,
    LinkBadInput,
    DirectNoSession,
    DirectQueued,
    DirectResumed,
    DirectRefused,
    DirectWillQueue,
    DirectWillRelay,
    InterruptTitle,
    InterruptHint,
    DirectRelayed,
    DirectWillResume,
    DirectNotResumable,
    RegisterTitle,
    ForgetTitle,
    ProjectPathHint,
    ProjectRegistered,
    ProjectForgotten,
    ProjectNotListed,
    ProjectRegistryTitle,
    ProjectRegistryEmpty,
    ProjectRegistryHint,
    ProjectPresent,
    ProjectAbsent,
    /// A turn the agent closed having said and done nothing, with the remedy
    /// (turno-vacio-es-error design D6).
    EmptyTurn,
}

/// The text of a message in a language. Never empty.
#[must_use]
pub fn text(msg: Msg, lang: Lang) -> &'static str {
    match (msg, lang) {
        (Msg::Tagline, Lang::Es) => "plano de control spec-driven para agentes",
        (Msg::Tagline, Lang::En) => "spec-driven control plane for agents",
        (Msg::Connecting, Lang::Es) => "conectando...",
        (Msg::Connecting, Lang::En) => "connecting...",
        (Msg::Unreachable, Lang::Es) => "daemon inalcanzable",
        (Msg::Unreachable, Lang::En) => "daemon unreachable",
        (Msg::NoSessions, Lang::Es) => "sin sesiones — inicia trabajo de agente con /propose",
        (Msg::NoSessions, Lang::En) => "no sessions — start agent work with /propose",
        (Msg::NoProject, Lang::Es) => "este directorio no es un proyecto .meltemi/",
        (Msg::NoProject, Lang::En) => "this directory is not a .meltemi/ project",
        (Msg::NoPermissions, Lang::Es) => "sin permisos pendientes",
        (Msg::NoPermissions, Lang::En) => "no pending permissions",
        (Msg::NoAgents, Lang::Es) => "sin agentes detectados",
        (Msg::NoAgents, Lang::En) => "no agents detected",
        (Msg::RaceLoading, Lang::Es) => "leyendo las calles de la carrera...",
        (Msg::RaceLoading, Lang::En) => "reading the race lanes...",
        (Msg::RaceEmpty, Lang::Es) => "sin competidores en esta tarea",
        (Msg::RaceEmpty, Lang::En) => "no competitors on this task",
        (Msg::RaceUnknown, Lang::Es) => "sin registro",
        (Msg::RaceUnknown, Lang::En) => "unrecorded",
        (Msg::RaceCommitted, Lang::Es) => "comiteada",
        (Msg::RaceCommitted, Lang::En) => "committed",
        (Msg::RaceUncommitted, Lang::Es) => "sin commit",
        (Msg::RaceUncommitted, Lang::En) => "uncommitted",
        (Msg::RaceLaneHint, Lang::Es) => "j/k calle | flechas panear | Esc volver",
        (Msg::RaceLaneHint, Lang::En) => "j/k lane | arrows pan | Esc back",
        (Msg::FleetLoading, Lang::Es) => "consultando la flota...",
        (Msg::BucketDecision, Lang::Es) => "esperan tu decision",
        (Msg::BucketDecision, Lang::En) => "waiting on your decision",
        (Msg::BucketInstruction, Lang::Es) => "listas para tu instruccion",
        (Msg::BucketInstruction, Lang::En) => "ready for your instruction",
        (Msg::BucketWorking, Lang::Es) => "trabajando",
        (Msg::BucketWorking, Lang::En) => "working",
        (Msg::BucketStopped, Lang::Es) => "detenidas",
        (Msg::BucketStopped, Lang::En) => "stopped",
        (Msg::FleetLoading, Lang::En) => "querying the fleet...",
        (Msg::DoctorTitle, Lang::Es) => "Diagnóstico",
        (Msg::DoctorTitle, Lang::En) => "Diagnosis",
        (Msg::MachinesTitle, Lang::Es) => "Máquinas",
        (Msg::MachinesTitle, Lang::En) => "Machines",
        (Msg::MachinesNone, Lang::Es) => {
            "sin máquinas configuradas: se escriben en tu config.toml de usuario"
        }
        (Msg::MachinesNone, Lang::En) => "no machines configured: they go in your user config.toml",
        (Msg::MachinesHere, Lang::Es) => "aquí",
        (Msg::MachinesHere, Lang::En) => "here",
        (Msg::MachinesElsewhere, Lang::Es) => "esta conexión no es ninguna de ellas",
        (Msg::MachinesElsewhere, Lang::En) => "this connection is none of them",
        (Msg::IdentityTitle, Lang::Es) => "Identidad",
        (Msg::IdentityTitle, Lang::En) => "Identity",
        (Msg::IdentityWhose, Lang::Es) => {
            "la identidad es la de tu malla; Meltemi la lee, no la guarda"
        }
        (Msg::IdentityWhose, Lang::En) => {
            "the identity is your mesh's; Meltemi reads it, it does not keep it"
        }
        (Msg::IdentityNotConfigured, Lang::Es) => {
            "identidad apagada: sin tabla [identity] en tu configuración"
        }
        (Msg::IdentityNotConfigured, Lang::En) => {
            "identity is off: no [identity] table in your configuration"
        }
        (Msg::IdentityClientMissing, Lang::Es) => "no se encontró tu cliente de malla",
        (Msg::IdentityClientMissing, Lang::En) => "your mesh client was not found",
        (Msg::IdentityNotLinked, Lang::Es) => "este equipo no tiene sesión en tu malla",
        (Msg::IdentityNotLinked, Lang::En) => "this machine has no session on your mesh",
        (Msg::IdentityThisMachine, Lang::Es) => "este equipo",
        (Msg::IdentityThisMachine, Lang::En) => "this machine",
        (Msg::IdentityOnline, Lang::Es) => "en línea",
        (Msg::IdentityOnline, Lang::En) => "online",
        (Msg::IdentityOffline, Lang::Es) => "fuera de línea",
        (Msg::IdentityOffline, Lang::En) => "offline",
        (Msg::IdentityLastSeen, Lang::Es) => "visto",
        (Msg::IdentityLastSeen, Lang::En) => "last seen",
        (Msg::IdentityGestureHint, Lang::Es) => {
            "se imprime, no se ejecuta: córrelo tú y abrirá tu navegador"
        }
        (Msg::IdentityGestureHint, Lang::En) => {
            "printed, never run: run it yourself and it opens your browser"
        }
        (Msg::HarnessTitle, Lang::Es) => "Harness efectivo",
        (Msg::HarnessTitle, Lang::En) => "Effective harness",
        (Msg::HarnessNone, Lang::Es) => "sin harness configurado",
        (Msg::HarnessNone, Lang::En) => "no harness is configured",
        (Msg::HarnessGlobalOnly, Lang::Es) => "sin proyecto: solo tu harness global",
        (Msg::HarnessGlobalOnly, Lang::En) => "no project: only your global harness",
        (Msg::HarnessReadOnly, Lang::Es) => "solo lectura: las piezas viven en archivos",
        (Msg::HarnessReadOnly, Lang::En) => "read only: the pieces live in files",
        (Msg::HarnessCovered, Lang::Es) => "pisa a la de",
        (Msg::HarnessCovered, Lang::En) => "covers the one from",
        (Msg::HarnessUnknownAgent, Lang::Es) => {
            "identificador que el catalogo no conoce: nada se leyo"
        }
        (Msg::HarnessUnknownAgent, Lang::En) => {
            "an identifier the catalog does not know: nothing was read"
        }
        (Msg::HarnessNotApplied, Lang::Es) => "no aplica",
        (Msg::HarnessNotApplied, Lang::En) => "not applied",
        (Msg::HarnessLayerUser, Lang::Es) => "global",
        (Msg::HarnessLayerUser, Lang::En) => "global",
        (Msg::HarnessLayerUserAgent, Lang::Es) => "global por agente",
        (Msg::HarnessLayerUserAgent, Lang::En) => "global per agent",
        (Msg::HarnessLayerProject, Lang::Es) => "proyecto",
        (Msg::HarnessLayerProject, Lang::En) => "project",
        (Msg::HarnessLayerProjectAgent, Lang::Es) => "proyecto por agente",
        (Msg::HarnessLayerProjectAgent, Lang::En) => "project per agent",
        (Msg::FleetByoHint, Lang::Es) => {
            "trae tu propio agente: instala su CLI oficial (con su propia auth) \
             o declara uno en config con [[fleet.custom]]"
        }
        (Msg::FleetByoHint, Lang::En) => {
            "bring your own agent: install its official CLI (with its own auth) \
             or declare one in config with [[fleet.custom]]"
        }
        (Msg::TrayHint, Lang::Es) => {
            "Enter aprueba | s en esta sesión | r en el proyecto | d deniega | j/k mover"
        }
        (Msg::TrayHint, Lang::En) => {
            "Enter approves | s in this session | r in the project | d denies | j/k move"
        }
        (Msg::AutonomyTitle, Lang::Es) => "Autonomía de la sesión",
        (Msg::AutonomyTitle, Lang::En) => "Autonomy of the session",
        (Msg::AutonomyHint, Lang::Es) => "j/k mover | Enter cambia | Esc vuelve",
        (Msg::AutonomyHint, Lang::En) => "j/k move | Enter changes | Esc back",
        (Msg::AutonomyChanged, Lang::Es) => "autonomía de la sesión cambiada",
        (Msg::AutonomyChanged, Lang::En) => "the session's autonomy changed",
        (Msg::RuleNotSaved, Lang::Es) => {
            "la decisión se aplicó, pero la regla no se pudo guardar en"
        }
        (Msg::RuleNotSaved, Lang::En) => {
            "the decision was applied, but the rule could not be written to"
        }
        (Msg::NoRuleToMake, Lang::Es) => "no hay regla que crear para esta petición",
        (Msg::NoRuleToMake, Lang::En) => "there is no rule to make from this request",
        (Msg::HintKeys, Lang::Es) => "1-4 vistas | : paleta | ? ayuda | a permisos | q salir",
        (Msg::HintKeys, Lang::En) => "1-4 views | : palette | ? help | a permissions | q quit",
        (Msg::HintExitField, Lang::Es) => "Esc para salir",
        (Msg::HintExitField, Lang::En) => "Esc to exit",
        (Msg::QuitConfirm, Lang::Es) => "¿Salir de meltemi? Enter confirma - Esc cancela",
        (Msg::QuitConfirm, Lang::En) => "Quit meltemi? Enter confirms - Esc cancels",
        (Msg::HelpTitle, Lang::Es) => "Ayuda — mapa de teclas",
        (Msg::HelpTitle, Lang::En) => "Help — key map",
        (Msg::PaletteTitle, Lang::Es) => "Paleta de comandos",
        (Msg::PaletteTitle, Lang::En) => "Command palette",
        (Msg::OnboardingTitle, Lang::Es) => "Bienvenido a meltemi",
        (Msg::OnboardingTitle, Lang::En) => "Welcome to meltemi",
        (Msg::OnboardingBody, Lang::Es) => {
            "meltemi dirige tus agentes de codificacion; no es un editor ni un agente.\n\n\
             Teclas: 1-4 vistas | : paleta | ? ayuda | a permisos | q salir | Esc cierra overlays y campos de texto.\n\n\
             Pasos: daemon | proyecto .meltemi | agente (Flota) | propose (proximamente).\n\n\
             Esc o q para empezar."
        }
        (Msg::OnboardingBody, Lang::En) => {
            "meltemi drives your coding agents; it is not an editor nor an agent.\n\n\
             Keys: 1-4 views | : palette | ? help | a permissions | q quit | Esc closes overlays and text fields.\n\n\
             Steps: daemon | .meltemi project | agent (Fleet) | propose (coming soon).\n\n\
             Esc or q to start."
        }
        (Msg::DisconnectBanner, Lang::Es) => {
            "daemon inalcanzable - reconectando; los permisos pendientes se denegaran"
        }
        (Msg::DisconnectBanner, Lang::En) => {
            "daemon unreachable - reconnecting; pending permissions will be denied"
        }
        (Msg::SizeFloor, Lang::Es) => "terminal demasiado pequena; se requiere 80x24",
        (Msg::SizeFloor, Lang::En) => "terminal too small; 80x24 required",
        (Msg::LinkTitle, Lang::Es) => "Vincular una suscripción",
        (Msg::LinkTitle, Lang::En) => "Link a subscription",
        (Msg::LinkHint, Lang::Es) => {
            "escribe `agente nombre` (el nombre viaja tal cual) | Enter enviar | Esc cancelar"
        }
        (Msg::LinkHint, Lang::En) => {
            "type `agent name` (the name travels verbatim) | Enter send | Esc cancel"
        }
        (Msg::LinkBadInput, Lang::Es) => "vincular necesita dos palabras: `agente nombre`",
        (Msg::LinkBadInput, Lang::En) => "linking needs two words: `agent name`",
        (Msg::DirectTitle, Lang::Es) => "Dirigir la sesión",
        (Msg::DirectTitle, Lang::En) => "Direct the session",
        (Msg::DirectHint, Lang::Es) => {
            "el texto viaja tal cual se escribe | Tab interrumpe el turno - Enter envía"
        }
        (Msg::DirectHint, Lang::En) => {
            "the text travels exactly as typed | Tab interrupts the turn - Enter sends"
        }
        (Msg::DirectNoSession, Lang::Es) => {
            "ninguna sesión seleccionada: elige una en Sesiones y vuelve a dirigir"
        }
        (Msg::DirectNoSession, Lang::En) => {
            "no session selected: pick one in Sessions and direct it again"
        }
        // The turn in flight is not interrupted: the instruction waits its turn,
        // and the position says how long the queue is.
        (Msg::DirectQueued, Lang::Es) => "encolada, sin interrumpir el turno en curso: turno",
        (Msg::DirectQueued, Lang::En) => "queued without interrupting the turn in flight: turn",
        (Msg::DirectResumed, Lang::Es) => "sesión reanudada con la instrucción",
        (Msg::DirectResumed, Lang::En) => "session resumed with the instruction",
        (Msg::DirectRefused, Lang::Es) => "la sesión no admite la instrucción",
        (Msg::DirectRefused, Lang::En) => "the session does not accept the instruction",
        // What directing will do, said before the instruction is written.
        (Msg::DirectWillQueue, Lang::Es) => "se encolará como siguiente turno de esta sesión",
        (Msg::DirectWillQueue, Lang::En) => "it will be queued as this session's next turn",
        // Said in the order it happens, and naming what is lost: the turn in
        // flight stops where it is. Work already done stays done — the session
        // does not end and nothing is rolled back — but the turn does not finish.
        (Msg::DirectWillRelay, Lang::Es) => {
            "interrumpirá el turno en curso y lo relevará con esta instrucción;              la sesión sigue viva"
        }
        (Msg::DirectWillRelay, Lang::En) => {
            "it will interrupt the turn in flight and relay it with this instruction;              the session stays alive"
        }
        (Msg::InterruptTitle, Lang::Es) => "Interrumpir y relevar",
        (Msg::InterruptTitle, Lang::En) => "Interrupt and relay",
        (Msg::InterruptHint, Lang::Es) => {
            "Tab vuelve a encolar sin interrumpir | Enter envía - Esc cancela"
        }
        (Msg::InterruptHint, Lang::En) => {
            "Tab goes back to queueing without interrupting | Enter sends - Esc cancels"
        }
        (Msg::DirectRelayed, Lang::Es) => "turno interrumpido y relevado por la instrucción",
        (Msg::DirectRelayed, Lang::En) => "turn interrupted and relayed by the instruction",
        (Msg::DirectWillResume, Lang::Es) => "reanudará esta sesión con la instrucción",
        (Msg::DirectWillResume, Lang::En) => "it will resume this session with the instruction",
        (Msg::DirectNotResumable, Lang::Es) => {
            "esta sesión terminó y su agente no admite reanudación: no hay envío que ofrecer — \
             arranca una sesión sobre el mismo proyecto"
        }
        (Msg::DirectNotResumable, Lang::En) => {
            "this session ended and its agent cannot be resumed: there is no send to offer — \
             start a session on the same project"
        }
        (Msg::RegisterTitle, Lang::Es) => "Dar de alta un proyecto",
        (Msg::RegisterTitle, Lang::En) => "Register a project",
        (Msg::ForgetTitle, Lang::Es) => "Dar de baja un proyecto",
        (Msg::ForgetTitle, Lang::En) => "Forget a project",
        (Msg::ProjectPathHint, Lang::Es) => {
            "ruta absoluta, tal cual se escribe | Enter confirma - Esc cancela"
        }
        (Msg::ProjectPathHint, Lang::En) => {
            "absolute path, exactly as typed | Enter confirms - Esc cancels"
        }
        (Msg::ProjectRegistered, Lang::Es) => "proyecto dado de alta",
        (Msg::ProjectRegistered, Lang::En) => "project registered",
        // The whole point of the wording: forgetting governs the listing, and
        // nothing else. Sessions, logs and the tree itself stay where they are.
        (Msg::ProjectForgotten, Lang::Es) => {
            "fuera del listado; no se borró nada y reaparece al volver a usarlo"
        }
        (Msg::ProjectForgotten, Lang::En) => {
            "dropped from the listing; nothing was deleted and it returns when used again"
        }
        (Msg::ProjectNotListed, Lang::Es) => "no estaba en el listado: nada cambió",
        (Msg::ProjectNotListed, Lang::En) => "it was not in the listing: nothing changed",
        (Msg::ProjectRegistryTitle, Lang::Es) => "Registro de proyectos",
        (Msg::ProjectRegistryTitle, Lang::En) => "Project registry",
        (Msg::ProjectRegistryEmpty, Lang::Es) => "el registro no tiene proyectos todavía",
        (Msg::ProjectRegistryEmpty, Lang::En) => "the registry holds no project yet",
        (Msg::ProjectRegistryHint, Lang::Es) => {
            ": projects register <ruta> da de alta | : projects forget <ruta> da de baja"
        }
        (Msg::ProjectRegistryHint, Lang::En) => {
            ": projects register <path> adds | : projects forget <path> drops"
        }
        (Msg::ProjectPresent, Lang::Es) => "presente",
        (Msg::ProjectPresent, Lang::En) => "present",
        (Msg::ProjectAbsent, Lang::Es) => "ausente",
        (Msg::ProjectAbsent, Lang::En) => "missing",
        (Msg::EmptyTurn, Lang::Es) => {
            "turno vacío — el agente terminó sin decir ni hacer nada; si no lo esperabas, \
             pruébalo por su cuenta y revisa su proveedor y sus credenciales"
        }
        (Msg::EmptyTurn, Lang::En) => {
            "empty turn — the agent ended without saying or doing anything; if you did not \
             expect that, try it on its own and check its provider and credentials"
        }
    }
}

/// Every message key, for the completeness test.
pub const ALL: &[Msg] = &[
    Msg::Tagline,
    Msg::Connecting,
    Msg::Unreachable,
    Msg::NoSessions,
    Msg::NoProject,
    Msg::NoPermissions,
    Msg::NoAgents,
    Msg::FleetLoading,
    Msg::BucketDecision,
    Msg::BucketInstruction,
    Msg::BucketWorking,
    Msg::BucketStopped,
    Msg::HarnessTitle,
    Msg::HarnessNone,
    Msg::HarnessGlobalOnly,
    Msg::HarnessReadOnly,
    Msg::HarnessCovered,
    Msg::HarnessUnknownAgent,
    Msg::HarnessNotApplied,
    Msg::HarnessLayerUser,
    Msg::HarnessLayerUserAgent,
    Msg::HarnessLayerProject,
    Msg::HarnessLayerProjectAgent,
    Msg::IdentityTitle,
    Msg::IdentityWhose,
    Msg::IdentityNotConfigured,
    Msg::IdentityClientMissing,
    Msg::IdentityNotLinked,
    Msg::IdentityThisMachine,
    Msg::IdentityOnline,
    Msg::IdentityOffline,
    Msg::IdentityLastSeen,
    Msg::IdentityGestureHint,
    Msg::MachinesTitle,
    Msg::DoctorTitle,
    Msg::MachinesNone,
    Msg::MachinesHere,
    Msg::MachinesElsewhere,
    Msg::RaceLoading,
    Msg::RaceEmpty,
    Msg::RaceUnknown,
    Msg::RaceCommitted,
    Msg::RaceUncommitted,
    Msg::RaceLaneHint,
    Msg::FleetByoHint,
    Msg::TrayHint,
    Msg::AutonomyTitle,
    Msg::AutonomyHint,
    Msg::AutonomyChanged,
    Msg::RuleNotSaved,
    Msg::NoRuleToMake,
    Msg::HintKeys,
    Msg::HintExitField,
    Msg::QuitConfirm,
    Msg::HelpTitle,
    Msg::PaletteTitle,
    Msg::OnboardingTitle,
    Msg::OnboardingBody,
    Msg::DisconnectBanner,
    Msg::SizeFloor,
    Msg::DirectTitle,
    Msg::DirectHint,
    Msg::LinkTitle,
    Msg::LinkHint,
    Msg::LinkBadInput,
    Msg::DirectNoSession,
    Msg::DirectQueued,
    Msg::DirectResumed,
    Msg::DirectRefused,
    Msg::DirectWillQueue,
    Msg::DirectWillResume,
    Msg::DirectNotResumable,
    Msg::RegisterTitle,
    Msg::ForgetTitle,
    Msg::ProjectPathHint,
    Msg::ProjectRegistered,
    Msg::ProjectForgotten,
    Msg::ProjectNotListed,
    Msg::ProjectRegistryTitle,
    Msg::ProjectRegistryEmpty,
    Msg::ProjectRegistryHint,
    Msg::ProjectPresent,
    Msg::ProjectAbsent,
    Msg::EmptyTurn,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_has_both_languages_non_empty() {
        for &m in ALL {
            assert!(!text(m, Lang::Es).is_empty(), "missing ES for {m:?}");
            assert!(!text(m, Lang::En).is_empty(), "missing EN for {m:?}");
        }
    }

    #[test]
    fn language_resolves_from_locale() {
        assert_eq!(Lang::from_locale(Some("en_US.UTF-8")), Lang::En);
        assert_eq!(Lang::from_locale(Some("es_CL.UTF-8")), Lang::Es);
        assert_eq!(Lang::from_locale(None), Lang::Es);
    }
}
