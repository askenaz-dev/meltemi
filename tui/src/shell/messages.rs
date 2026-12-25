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
    /// The entry of the mode that stops asking in the autonomy list, apart from
    /// the others; the ellipsis that says it opens something is a glyph
    /// (modo-sin-preguntas D7).
    FullItem,
    FullItemHint,
    /// Leaving the mode, first in the list while it is in force. `{mode}` is the
    /// mode the session goes back to.
    FullBack,
    FullBackHint,
    /// The warning a person reads before the mode is put in force. Its sentences
    /// are the desktop's, so the same act reads the same on every surface.
    FullAskTitle,
    FullAskBody,
    FullAskSame,
    /// Said when the rules could not be counted: true either way.
    FullAskDenies,
    FullAskDeniesNone,
    FullAskDeniesOne,
    FullAskDeniesMany,
    FullAskRules,
    FullAskLog,
    FullAskRestoreAt,
    /// The `{time}` of a restore point that is not of today: its hour, then
    /// its day.
    FullAskRestoreDay,
    FullAskRestoreNone,
    FullAskQuestions,
    FullAskWindow,
    FullAskUntil,
    FullUntilTurn,
    FullUntilSession,
    FullAskCancel,
    FullAskConfirm,
    FullAskHint,
    /// The reach beside the mode's name, wherever the mode is shown in force.
    FullReachTurn,
    FullReachSession,
    /// What a change of autonomy says in the conversation (D7, D8).
    FullEnteredTurn,
    FullEnteredSession,
    FullLeftTurn,
    FullLeftPerson,
    FullLeftSession,
    FullResumed,
    /// The account of a stretch: how many calls the mode granted, and of what
    /// kind. `{kinds}` names only the kinds that were used.
    FullGrantedNone,
    FullGrantedOne,
    FullGrantedMany,
    FullKindCommandsOne,
    FullKindCommandsMany,
    FullKindNetworkOne,
    FullKindNetworkMany,
    FullKindOutsideOne,
    FullKindOutsideMany,
    FullKindGoverningOne,
    FullKindGoverningMany,
    FullKindRemovalsOne,
    FullKindRemovalsMany,
    FullKindOtherOne,
    FullKindOtherMany,
    /// The word before the last item of a list.
    ListAnd,
    /// A change of autonomy that is not the mode that stops asking. `{mode}` is
    /// the mode now in force.
    AutonomyNow,
    RuleNotSaved,
    NoRuleToMake,
    HintKeys,
    /// The list of notices, as the footer names its key.
    HintNotices,
    /// How many notices nobody has looked at. `{n}` is the count.
    NoticesUnseen,
    NoticesTitle,
    NoticesEmpty,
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
    RulesTitle,
    RulesHint,
    RulesNone,
    RulesNoneWaiting,
    RulesLoading,
    RulesWaitingWord,
    RulesAcceptedWord,
    RulesDenyWord,
    RulesNew,
    RulesBroad,
    RulesGone,
    RulesNote,
    RulesConfirm,
    RulesConfirmBroad,
    RulesConfirmKeys,
    RulesAccepted,
    RulesLeft,
    RulesWithdrawn,
    RulesChanged,
    RulesNotWaiting,
    RulesNotAccepted,
    TrayWaitingRule,
    TrayWaitingRuleKey,
    FleetHeaderOne,
    FleetHeaderMany,
    FleetStateReady,
    FleetStateAdapterMissing,
    FleetStateNotLaunchable,
    FleetStateCliMissing,
    FleetStateNotInstalled,
    FleetProjectAgent,
    FleetDefaultConfig,
    FleetConfigAccount,
    FleetConfigHandWritten,
    FleetOrphans,
    FleetOrphanPoints,
    FleetUnfold,
    FleetFold,
    LinkId,
    LinkReuses,
    LinkCreated,
    LinkNotCreated,
    RenameTitle,
    RenameHint,
    RenameKeeps,
    RenameBadInput,
    ConfigRenamed,
    ConfigNotRenamed,
    ConfigRemoved,
    ConfigNotRemoved,
    RefusedLabelEmpty,
    RefusedLabelTooLong,
    RefusedLabelInvalid,
    RefusedLabelTaken,
    RefusedNameInvalid,
    RefusedNameTaken,
    RefusedContextVarRequired,
    RefusedContextVarInvalid,
    RefusedAgentUnknown,
    RefusedHandWritten,
    RefusedNotFound,
    DirectNoSession,
    DirectQueued,
    DirectResumed,
    DirectRetried,
    DirectHandedOff,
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
        (Msg::NoAgents, Lang::Es) => "ningún agente instalado",
        (Msg::NoAgents, Lang::En) => "no agent installed",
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
        (Msg::FullItem, Lang::Es) => "Sin preguntas",
        (Msg::FullItem, Lang::En) => "No questions",
        (Msg::FullItemHint, Lang::Es) => {
            "Concede todo salvo lo que denegaste por escrito. Pide confirmación"
        }
        (Msg::FullItemHint, Lang::En) => {
            "Grants everything but what you denied in writing. Asks you to confirm"
        }
        (Msg::FullBack, Lang::Es) => "Volver a «{mode}»",
        (Msg::FullBack, Lang::En) => "Back to \"{mode}\"",
        (Msg::FullBackHint, Lang::Es) => "sale de sin preguntas ahora, sin confirmar",
        (Msg::FullBackHint, Lang::En) => "leaves no questions now, with nothing to confirm",
        (Msg::FullAskTitle, Lang::Es) => "Trabajar sin preguntas",
        (Msg::FullAskTitle, Lang::En) => "Work with no questions",
        (Msg::FullAskBody, Lang::Es) => {
            "El agente ejecutará comandos, usará la red y cambiará archivos dentro y fuera de este proyecto sin pedirte permiso."
        }
        (Msg::FullAskBody, Lang::En) => {
            "The agent will run commands, use the network and change files inside and outside this project without asking you."
        }
        (Msg::FullAskSame, Lang::Es) => "Lo que sigue igual",
        (Msg::FullAskSame, Lang::En) => "What stays the same",
        (Msg::FullAskDenies, Lang::Es) => "Lo que denegaste por escrito sigue denegado.",
        (Msg::FullAskDenies, Lang::En) => "What you denied in writing stays denied.",
        (Msg::FullAskDeniesNone, Lang::Es) => "No tienes reglas de denegación.",
        (Msg::FullAskDeniesNone, Lang::En) => "You have no deny rules.",
        (Msg::FullAskDeniesOne, Lang::Es) => {
            "Lo que denegaste por escrito sigue denegado (1 regla)."
        }
        (Msg::FullAskDeniesOne, Lang::En) => "What you denied in writing stays denied (1 rule).",
        (Msg::FullAskDeniesMany, Lang::Es) => {
            "Lo que denegaste por escrito sigue denegado ({n} reglas)."
        }
        (Msg::FullAskDeniesMany, Lang::En) => {
            "What you denied in writing stays denied ({n} rules)."
        }
        (Msg::FullAskRules, Lang::Es) => {
            "Las reglas y la configuración de Meltemi siguen pidiéndote permiso."
        }
        (Msg::FullAskRules, Lang::En) => "Meltemi's rules and configuration still ask you.",
        (Msg::FullAskLog, Lang::Es) => "Cada llamada queda en el registro de la sesión.",
        (Msg::FullAskLog, Lang::En) => "Every call stays in the session's log.",
        (Msg::FullAskRestoreAt, Lang::Es) => {
            "Punto de restauración de las {time}: deshace lo que cambie dentro del proyecto, no lo que salga de él."
        }
        (Msg::FullAskRestoreAt, Lang::En) => {
            "Restore point of {time}: it undoes what changes inside the project, not what leaves it."
        }
        (Msg::FullAskRestoreDay, Lang::Es) => "{hour} del {day}",
        (Msg::FullAskRestoreDay, Lang::En) => "{hour} on {day}",
        (Msg::FullAskRestoreNone, Lang::Es) => {
            "Esta sesión no tiene punto de restauración. Lo que el agente borre no se podrá deshacer desde Meltemi."
        }
        (Msg::FullAskRestoreNone, Lang::En) => {
            "This session has no restore point. What the agent deletes cannot be undone from Meltemi."
        }
        (Msg::FullAskQuestions, Lang::Es) => "Si el agente te pregunta algo, te seguirá esperando.",
        (Msg::FullAskQuestions, Lang::En) => {
            "If the agent asks you something, it will still wait for you."
        }
        (Msg::FullAskWindow, Lang::Es) => "Sigue concediendo aunque cierres la ventana.",
        (Msg::FullAskWindow, Lang::En) => "It keeps granting if you close the window.",
        (Msg::FullAskUntil, Lang::Es) => "Hasta cuándo",
        (Msg::FullAskUntil, Lang::En) => "Until when",
        (Msg::FullUntilTurn, Lang::Es) => "Hasta que termine este turno",
        (Msg::FullUntilTurn, Lang::En) => "Until this turn ends",
        (Msg::FullUntilSession, Lang::Es) => "Toda la sesión",
        (Msg::FullUntilSession, Lang::En) => "The whole session",
        (Msg::FullAskCancel, Lang::Es) => "Cancelar",
        (Msg::FullAskCancel, Lang::En) => "Cancel",
        (Msg::FullAskConfirm, Lang::Es) => "Activar sin preguntas",
        (Msg::FullAskConfirm, Lang::En) => "Turn on no questions",
        (Msg::FullAskHint, Lang::Es) => {
            "j/k alcance | Tab opción | Enter y Esc cancelan | y sobre «Activar sin preguntas» activa"
        }
        (Msg::FullAskHint, Lang::En) => {
            "j/k reach | Tab option | Enter and Esc cancel | y on \"Turn on no questions\" turns it on"
        }
        (Msg::FullReachTurn, Lang::Es) => "este turno",
        (Msg::FullReachTurn, Lang::En) => "this turn",
        (Msg::FullReachSession, Lang::Es) => "toda la sesión",
        (Msg::FullReachSession, Lang::En) => "the whole session",
        (Msg::FullEnteredTurn, Lang::Es) => "Sin preguntas hasta que termine este turno.",
        (Msg::FullEnteredTurn, Lang::En) => "No questions until this turn ends.",
        (Msg::FullEnteredSession, Lang::Es) => "Sin preguntas toda la sesión.",
        (Msg::FullEnteredSession, Lang::En) => "No questions for the whole session.",
        (Msg::FullLeftTurn, Lang::Es) => "Sin preguntas terminó con el turno.",
        (Msg::FullLeftTurn, Lang::En) => "No questions ended with the turn.",
        (Msg::FullLeftPerson, Lang::Es) => "Saliste de sin preguntas. Ahora: «{mode}».",
        (Msg::FullLeftPerson, Lang::En) => "You left no questions. Now: \"{mode}\".",
        (Msg::FullLeftSession, Lang::Es) => "Sin preguntas terminó con la sesión.",
        (Msg::FullLeftSession, Lang::En) => "No questions ended with the session.",
        (Msg::FullResumed, Lang::Es) => {
            "Esta conversación corría sin preguntas. Ahora está en «{mode}»."
        }
        (Msg::FullResumed, Lang::En) => {
            "This conversation ran with no questions. It is now in \"{mode}\"."
        }
        (Msg::FullGrantedNone, Lang::Es) => "No concedió ninguna llamada.",
        (Msg::FullGrantedNone, Lang::En) => "It granted no call.",
        (Msg::FullGrantedOne, Lang::Es) => "Concedió 1 llamada: {kinds}.",
        (Msg::FullGrantedOne, Lang::En) => "It granted 1 call: {kinds}.",
        (Msg::FullGrantedMany, Lang::Es) => "Concedió {n} llamadas: {kinds}.",
        (Msg::FullGrantedMany, Lang::En) => "It granted {n} calls: {kinds}.",
        (Msg::FullKindCommandsOne, Lang::Es) => "1 comando",
        (Msg::FullKindCommandsOne, Lang::En) => "1 command",
        (Msg::FullKindCommandsMany, Lang::Es) => "{n} comandos",
        (Msg::FullKindCommandsMany, Lang::En) => "{n} commands",
        (Msg::FullKindNetworkOne, Lang::Es) => "1 salida a la red",
        (Msg::FullKindNetworkOne, Lang::En) => "1 call to the network",
        (Msg::FullKindNetworkMany, Lang::Es) => "{n} salidas a la red",
        (Msg::FullKindNetworkMany, Lang::En) => "{n} calls to the network",
        (Msg::FullKindOutsideOne, Lang::Es) => "1 fuera del proyecto",
        (Msg::FullKindOutsideOne, Lang::En) => "1 outside the project",
        (Msg::FullKindOutsideMany, Lang::Es) => "{n} fuera del proyecto",
        (Msg::FullKindOutsideMany, Lang::En) => "{n} outside the project",
        (Msg::FullKindGoverningOne, Lang::Es) => {
            "1 archivo que cambia lo que el agente puede hacer"
        }
        (Msg::FullKindGoverningOne, Lang::En) => "1 file that changes what the agent may do",
        (Msg::FullKindGoverningMany, Lang::Es) => {
            "{n} archivos que cambian lo que el agente puede hacer"
        }
        (Msg::FullKindGoverningMany, Lang::En) => "{n} files that change what the agent may do",
        (Msg::FullKindRemovalsOne, Lang::Es) => "1 borrado o movimiento",
        (Msg::FullKindRemovalsOne, Lang::En) => "1 deletion or move",
        (Msg::FullKindRemovalsMany, Lang::Es) => "{n} borrados o movimientos",
        (Msg::FullKindRemovalsMany, Lang::En) => "{n} deletions or moves",
        (Msg::FullKindOtherOne, Lang::Es) => "1 más",
        (Msg::FullKindOtherOne, Lang::En) => "1 more",
        (Msg::FullKindOtherMany, Lang::Es) => "{n} más",
        (Msg::FullKindOtherMany, Lang::En) => "{n} more",
        (Msg::ListAnd, Lang::Es) => "y",
        (Msg::ListAnd, Lang::En) => "and",
        (Msg::AutonomyNow, Lang::Es) => "autonomía: {mode}",
        (Msg::AutonomyNow, Lang::En) => "autonomy: {mode}",
        (Msg::RuleNotSaved, Lang::Es) => {
            "la decisión se aplicó, pero la regla no se pudo guardar en"
        }
        (Msg::RuleNotSaved, Lang::En) => {
            "the decision was applied, but the rule could not be written to"
        }
        (Msg::NoRuleToMake, Lang::Es) => "no hay regla que crear para esta petición",
        (Msg::NoRuleToMake, Lang::En) => "there is no rule to make from this request",
        (Msg::HintKeys, Lang::Es) => {
            "1-4 vistas | : paleta | ? ayuda | a permisos | b avisos | q salir"
        }
        (Msg::HintKeys, Lang::En) => {
            "1-4 views | : palette | ? help | a permissions | b notices | q quit"
        }
        (Msg::HintNotices, Lang::Es) => "b avisos",
        (Msg::HintNotices, Lang::En) => "b notices",
        (Msg::NoticesUnseen, Lang::Es) => "{n} sin ver",
        (Msg::NoticesUnseen, Lang::En) => "{n} unseen",
        (Msg::NoticesTitle, Lang::Es) => "Avisos",
        (Msg::NoticesTitle, Lang::En) => "Notices",
        (Msg::NoticesEmpty, Lang::Es) => "No hay avisos.",
        (Msg::NoticesEmpty, Lang::En) => "No notices.",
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
        (Msg::LinkTitle, Lang::Es) => "Nueva configuración",
        (Msg::LinkTitle, Lang::En) => "New configuration",
        (Msg::LinkHint, Lang::Es) => {
            "escribe `agente nombre`: el nombre es libre y viaja tal cual | Enter crear | Esc cancelar"
        }
        (Msg::LinkHint, Lang::En) => {
            "type `agent name`: the name is free and travels verbatim | Enter create | Esc cancel"
        }
        (Msg::LinkBadInput, Lang::Es) => "falta el nombre: escribe `agente nombre`",
        (Msg::LinkBadInput, Lang::En) => "the name is missing: type `agent name`",
        (Msg::FleetHeaderOne, Lang::Es) => {
            "registro {version} — 1 agente instalado, {absent} sin instalar"
        }
        (Msg::FleetHeaderOne, Lang::En) => {
            "registry {version} — 1 agent installed, {absent} not installed"
        }
        (Msg::FleetHeaderMany, Lang::Es) => {
            "registro {version} — {installed} agentes instalados, {absent} sin instalar"
        }
        (Msg::FleetHeaderMany, Lang::En) => {
            "registry {version} — {installed} agents installed, {absent} not installed"
        }
        (Msg::FleetStateReady, Lang::Es) => "listo",
        (Msg::FleetStateReady, Lang::En) => "ready",
        (Msg::FleetStateAdapterMissing, Lang::Es) => "falta el adaptador",
        (Msg::FleetStateAdapterMissing, Lang::En) => "adapter missing",
        (Msg::FleetStateNotLaunchable, Lang::Es) => "instalado, no se puede lanzar",
        (Msg::FleetStateNotLaunchable, Lang::En) => "installed, cannot be launched",
        (Msg::FleetStateCliMissing, Lang::Es) => "falta el CLI oficial",
        (Msg::FleetStateCliMissing, Lang::En) => "official CLI missing",
        (Msg::FleetStateNotInstalled, Lang::Es) => "sin instalar",
        (Msg::FleetStateNotInstalled, Lang::En) => "not installed",
        (Msg::FleetProjectAgent, Lang::Es) => "agente de este proyecto",
        (Msg::FleetProjectAgent, Lang::En) => "this project's agent",
        (Msg::FleetDefaultConfig, Lang::Es) => "Predeterminada",
        (Msg::FleetDefaultConfig, Lang::En) => "Default",
        (Msg::FleetConfigAccount, Lang::Es) => "cuenta",
        (Msg::FleetConfigAccount, Lang::En) => "account",
        (Msg::FleetConfigHandWritten, Lang::Es) => "escrita a mano",
        (Msg::FleetConfigHandWritten, Lang::En) => "written by hand",
        (Msg::FleetOrphans, Lang::Es) => "sin agente en el catálogo",
        (Msg::FleetOrphans, Lang::En) => "no agent in the catalog",
        (Msg::FleetOrphanPoints, Lang::Es) => "apunta a {agent}, que no está en el catálogo",
        (Msg::FleetOrphanPoints, Lang::En) => "points to {agent}, which is not in the catalog",
        (Msg::FleetUnfold, Lang::Es) => "desplegar",
        (Msg::FleetUnfold, Lang::En) => "unfold",
        (Msg::FleetFold, Lang::Es) => "plegar",
        (Msg::FleetFold, Lang::En) => "fold",
        (Msg::LinkId, Lang::Es) => "identificador: {id}",
        (Msg::LinkId, Lang::En) => "identifier: {id}",
        (Msg::LinkReuses, Lang::Es) => {
            "ya hay una carpeta con ese identificador, de una configuración anterior: se reutiliza"
        }
        (Msg::LinkReuses, Lang::En) => {
            "there is already a folder with that identifier, from an earlier configuration: it is reused"
        }
        (Msg::LinkCreated, Lang::Es) => {
            "configuración «{name}» ({id}) creada; inicia sesión en ella una vez: {gesture}"
        }
        (Msg::LinkCreated, Lang::En) => {
            "configuration “{name}” ({id}) created; sign in to it once: {gesture}"
        }
        (Msg::LinkNotCreated, Lang::Es) => "«{name}» no se creó: {why}",
        (Msg::LinkNotCreated, Lang::En) => "“{name}” was not created: {why}",
        (Msg::RenameTitle, Lang::Es) => "Cambiar el nombre de una configuración",
        (Msg::RenameTitle, Lang::En) => "Rename a configuration",
        (Msg::RenameHint, Lang::Es) => {
            "escribe `identificador nombre nuevo` | Enter cambiar | Esc cancelar"
        }
        (Msg::RenameHint, Lang::En) => "type `identifier new name` | Enter rename | Esc cancel",
        (Msg::RenameKeeps, Lang::Es) => "el identificador y la carpeta no cambian",
        (Msg::RenameKeeps, Lang::En) => "the identifier and the folder do not change",
        (Msg::RenameBadInput, Lang::Es) => {
            "falta el nombre nuevo: escribe `identificador nombre nuevo`"
        }
        (Msg::RenameBadInput, Lang::En) => "the new name is missing: type `identifier new name`",
        (Msg::ConfigRenamed, Lang::Es) => "`{id}` ahora se llama «{name}»",
        (Msg::ConfigRenamed, Lang::En) => "`{id}` is now called “{name}”",
        (Msg::ConfigNotRenamed, Lang::Es) => "`{id}` no cambió de nombre a «{name}»: {why}",
        (Msg::ConfigNotRenamed, Lang::En) => "`{id}` was not renamed to “{name}”: {why}",
        (Msg::ConfigRemoved, Lang::Es) => "configuración `{id}` quitada; su carpeta queda en {dir}",
        (Msg::ConfigRemoved, Lang::En) => "configuration `{id}` removed; its folder stays at {dir}",
        (Msg::ConfigNotRemoved, Lang::Es) => "`{id}` no se quitó: {why}",
        (Msg::ConfigNotRemoved, Lang::En) => "`{id}` was not removed: {why}",
        (Msg::RefusedLabelEmpty, Lang::Es) => "falta el nombre",
        (Msg::RefusedLabelEmpty, Lang::En) => "the name is missing",
        (Msg::RefusedLabelTooLong, Lang::Es) => "el nombre admite hasta 60 caracteres",
        (Msg::RefusedLabelTooLong, Lang::En) => "the name takes up to 60 characters",
        (Msg::RefusedLabelInvalid, Lang::Es) => "el nombre no puede tener saltos de línea",
        (Msg::RefusedLabelInvalid, Lang::En) => "the name cannot have line breaks",
        (Msg::RefusedLabelTaken, Lang::Es) => {
            "`{whose}` ya tiene una configuración llamada «{name}»"
        }
        (Msg::RefusedLabelTaken, Lang::En) => {
            "`{whose}` already has a configuration called “{name}”"
        }
        (Msg::RefusedNameInvalid, Lang::Es) => {
            "el identificador solo admite minúsculas, cifras y guiones, y no un nombre reservado por Windows"
        }
        (Msg::RefusedNameInvalid, Lang::En) => {
            "the identifier takes only lowercase letters, digits and hyphens, and not a name Windows reserves"
        }
        (Msg::RefusedNameTaken, Lang::Es) => {
            "ese identificador ya nombra un agente u otra configuración"
        }
        (Msg::RefusedNameTaken, Lang::En) => {
            "that identifier already names an agent or another configuration"
        }
        (Msg::RefusedContextVarRequired, Lang::Es) => {
            "`{whose}` no declara su variable de carpeta: créala desde el escritorio, que la pide, o escríbela en config.toml (`[[fleet.profile]]`)"
        }
        (Msg::RefusedContextVarRequired, Lang::En) => {
            "`{whose}` declares no folder variable: create it from the desktop, which asks for it, or write it in config.toml (`[[fleet.profile]]`)"
        }
        (Msg::RefusedContextVarInvalid, Lang::Es) => {
            "la variable va en mayúsculas, con cifras y guiones bajos, y no empieza por MELTEMI_"
        }
        (Msg::RefusedContextVarInvalid, Lang::En) => {
            "the variable is written in capitals, with digits and underscores, and does not start with MELTEMI_"
        }
        (Msg::RefusedAgentUnknown, Lang::Es) => {
            "`{whose}` no está en el catálogo: mira los agentes con `fleet`"
        }
        (Msg::RefusedAgentUnknown, Lang::En) => {
            "`{whose}` is not in the catalog: see the agents with `fleet`"
        }
        (Msg::RefusedHandWritten, Lang::Es) => {
            "está escrita a mano: se cambia y se quita en su archivo"
        }
        (Msg::RefusedHandWritten, Lang::En) => {
            "it is written by hand: it is changed and removed in its file"
        }
        (Msg::RefusedNotFound, Lang::Es) => {
            "no hay ninguna configuración con ese identificador: míralos con `fleet`"
        }
        (Msg::RefusedNotFound, Lang::En) => {
            "there is no configuration with that identifier: see them with `fleet`"
        }
        (Msg::DirectTitle, Lang::Es) => "Dirigir la sesión",
        (Msg::DirectTitle, Lang::En) => "Direct the session",
        (Msg::DirectHint, Lang::Es) => {
            "el texto viaja tal cual se escribe | Tab interrumpe el turno - Enter envía"
        }
        (Msg::DirectHint, Lang::En) => {
            "the text travels exactly as typed | Tab interrupts the turn - Enter sends"
        }
        // reglas-de-un-repositorio-ajeno: the rules a repository brings.
        (Msg::RulesTitle, Lang::Es) => "Reglas del proyecto",
        (Msg::RulesTitle, Lang::En) => "Project rules",
        (Msg::RulesHint, Lang::Es) => {
            "Intro acepta la elegida · d la deja · r retira una aceptada · a acepta las que esperan · Esc cierra"
        }
        (Msg::RulesHint, Lang::En) => {
            "Enter accepts the selected one · d leaves it · r withdraws an accepted one · a accepts all that wait · Esc closes"
        }
        (Msg::RulesNone, Lang::Es) => "el archivo de reglas del proyecto no trae ninguna",
        (Msg::RulesNone, Lang::En) => "the project's rules file brings none",
        (Msg::RulesNoneWaiting, Lang::Es) => "ninguna regla del proyecto espera tu aceptación",
        (Msg::RulesNoneWaiting, Lang::En) => "no rule of the project waits for your acceptance",
        (Msg::RulesLoading, Lang::Es) => "leyendo las reglas del proyecto…",
        (Msg::RulesLoading, Lang::En) => "reading the project's rules…",
        (Msg::RulesWaitingWord, Lang::Es) => "espera",
        (Msg::RulesWaitingWord, Lang::En) => "waiting",
        (Msg::RulesAcceptedWord, Lang::Es) => "aceptada",
        (Msg::RulesAcceptedWord, Lang::En) => "accepted",
        (Msg::RulesDenyWord, Lang::Es) => "deniega",
        (Msg::RulesDenyWord, Lang::En) => "denies",
        (Msg::RulesNew, Lang::Es) => "nueva",
        (Msg::RulesNew, Lang::En) => "new",
        (Msg::RulesBroad, Lang::Es) => "no nombra comando ni ruta",
        (Msg::RulesBroad, Lang::En) => "names no command and no path",
        (Msg::RulesGone, Lang::Es) => "ya no está en el archivo; se olvida al aceptar o dejar",
        (Msg::RulesGone, Lang::En) => "no longer in the file; forgotten when you accept or leave",
        (Msg::RulesNote, Lang::Es) => {
            "Una regla aceptada del proyecto pesa más que tus reglas para todos los proyectos. Sin aceptarlas se trabaja igual: solo se pregunta más."
        }
        (Msg::RulesNote, Lang::En) => {
            "An accepted rule of the project weighs more than your rules for every project. Without accepting them you work the same: you are only asked more."
        }
        (Msg::RulesConfirm, Lang::Es) => "¿Aceptar las {n} reglas que esperan, en este equipo?",
        (Msg::RulesConfirm, Lang::En) => "Accept the {n} rules that wait, on this machine?",
        (Msg::RulesConfirmBroad, Lang::Es) => "! una no nombra comando ni ruta: {rule}",
        (Msg::RulesConfirmBroad, Lang::En) => "! one names no command and no path: {rule}",
        (Msg::RulesConfirmKeys, Lang::Es) => "y acepta - Esc cancela",
        (Msg::RulesConfirmKeys, Lang::En) => "y accepts - Esc cancels",
        (Msg::RulesAccepted, Lang::Es) => "rigen las reglas aceptadas del proyecto",
        (Msg::RulesAccepted, Lang::En) => "the accepted rules of the project now govern",
        (Msg::RulesLeft, Lang::Es) => "las reglas siguen sin aceptar",
        (Msg::RulesLeft, Lang::En) => "the rules stay unaccepted",
        (Msg::RulesWithdrawn, Lang::Es) => "la regla ya no rige: la próxima petición pregunta",
        (Msg::RulesWithdrawn, Lang::En) => "the rule no longer governs: the next request asks",
        (Msg::RulesChanged, Lang::Es) => {
            "Las reglas cambiaron mientras las mirabas. Míralas otra vez."
        }
        (Msg::RulesChanged, Lang::En) => {
            "The rules changed while you were looking at them. Look at them again."
        }
        (Msg::RulesNotWaiting, Lang::Es) => {
            "esa regla no espera: Intro y d son para las que esperan"
        }
        (Msg::RulesNotWaiting, Lang::En) => {
            "that rule does not wait: Enter and d are for those that do"
        }
        (Msg::RulesNotAccepted, Lang::Es) => "esa regla no está aceptada: r retira las aceptadas",
        (Msg::RulesNotAccepted, Lang::En) => "that rule is not accepted: r withdraws accepted ones",
        (Msg::TrayWaitingRule, Lang::Es) => {
            "Una regla de este proyecto lo permitiría. No rige porque no la has aceptado en este equipo."
        }
        (Msg::TrayWaitingRule, Lang::En) => {
            "A rule of this project would allow it. It does not govern because you have not accepted it on this machine."
        }
        (Msg::TrayWaitingRuleKey, Lang::Es) => "g revisa las reglas del proyecto",
        (Msg::TrayWaitingRuleKey, Lang::En) => "g reviews the project's rules",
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
        // Not a resumption: no session of the agent had been opened, so the
        // agent started again (conversacion-que-continua D5).
        (Msg::DirectRetried, Lang::Es) => "se intentó de nuevo con la instrucción",
        (Msg::DirectRetried, Lang::En) => "started again with the instruction",
        // Never a resumption: the agent does not remember, it was told
        // (conversacion-que-continua D9).
        (Msg::DirectHandedOff, Lang::Es) => "continuó con un informe: el agente empezó de nuevo",
        (Msg::DirectHandedOff, Lang::En) => "continued with a report: the agent started anew",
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
    Msg::FullItem,
    Msg::FullItemHint,
    Msg::FullBack,
    Msg::FullBackHint,
    Msg::FullAskTitle,
    Msg::FullAskBody,
    Msg::FullAskSame,
    Msg::FullAskDenies,
    Msg::FullAskDeniesNone,
    Msg::FullAskDeniesOne,
    Msg::FullAskDeniesMany,
    Msg::FullAskRules,
    Msg::FullAskLog,
    Msg::FullAskRestoreAt,
    Msg::FullAskRestoreDay,
    Msg::FullAskRestoreNone,
    Msg::FullAskQuestions,
    Msg::FullAskWindow,
    Msg::FullAskUntil,
    Msg::FullUntilTurn,
    Msg::FullUntilSession,
    Msg::FullAskCancel,
    Msg::FullAskConfirm,
    Msg::FullAskHint,
    Msg::FullReachTurn,
    Msg::FullReachSession,
    Msg::FullEnteredTurn,
    Msg::FullEnteredSession,
    Msg::FullLeftTurn,
    Msg::FullLeftPerson,
    Msg::FullLeftSession,
    Msg::FullResumed,
    Msg::FullGrantedNone,
    Msg::FullGrantedOne,
    Msg::FullGrantedMany,
    Msg::FullKindCommandsOne,
    Msg::FullKindCommandsMany,
    Msg::FullKindNetworkOne,
    Msg::FullKindNetworkMany,
    Msg::FullKindOutsideOne,
    Msg::FullKindOutsideMany,
    Msg::FullKindGoverningOne,
    Msg::FullKindGoverningMany,
    Msg::FullKindRemovalsOne,
    Msg::FullKindRemovalsMany,
    Msg::FullKindOtherOne,
    Msg::FullKindOtherMany,
    Msg::ListAnd,
    Msg::AutonomyNow,
    Msg::RuleNotSaved,
    Msg::NoRuleToMake,
    Msg::HintKeys,
    Msg::HintNotices,
    Msg::NoticesUnseen,
    Msg::NoticesTitle,
    Msg::NoticesEmpty,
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
    Msg::RulesTitle,
    Msg::RulesHint,
    Msg::RulesNone,
    Msg::RulesNoneWaiting,
    Msg::RulesLoading,
    Msg::RulesWaitingWord,
    Msg::RulesAcceptedWord,
    Msg::RulesDenyWord,
    Msg::RulesNew,
    Msg::RulesBroad,
    Msg::RulesGone,
    Msg::RulesNote,
    Msg::RulesConfirm,
    Msg::RulesConfirmBroad,
    Msg::RulesConfirmKeys,
    Msg::RulesAccepted,
    Msg::RulesLeft,
    Msg::RulesWithdrawn,
    Msg::RulesChanged,
    Msg::RulesNotWaiting,
    Msg::RulesNotAccepted,
    Msg::TrayWaitingRule,
    Msg::TrayWaitingRuleKey,
    Msg::FleetHeaderOne,
    Msg::FleetHeaderMany,
    Msg::FleetStateReady,
    Msg::FleetStateAdapterMissing,
    Msg::FleetStateNotLaunchable,
    Msg::FleetStateCliMissing,
    Msg::FleetStateNotInstalled,
    Msg::FleetProjectAgent,
    Msg::FleetDefaultConfig,
    Msg::FleetConfigAccount,
    Msg::FleetConfigHandWritten,
    Msg::FleetOrphans,
    Msg::FleetOrphanPoints,
    Msg::FleetUnfold,
    Msg::FleetFold,
    Msg::LinkId,
    Msg::LinkReuses,
    Msg::LinkCreated,
    Msg::LinkNotCreated,
    Msg::RenameTitle,
    Msg::RenameHint,
    Msg::RenameKeeps,
    Msg::RenameBadInput,
    Msg::ConfigRenamed,
    Msg::ConfigNotRenamed,
    Msg::ConfigRemoved,
    Msg::ConfigNotRemoved,
    Msg::RefusedLabelEmpty,
    Msg::RefusedLabelTooLong,
    Msg::RefusedLabelInvalid,
    Msg::RefusedLabelTaken,
    Msg::RefusedNameInvalid,
    Msg::RefusedNameTaken,
    Msg::RefusedContextVarRequired,
    Msg::RefusedContextVarInvalid,
    Msg::RefusedAgentUnknown,
    Msg::RefusedHandWritten,
    Msg::RefusedNotFound,
    Msg::DirectNoSession,
    Msg::DirectQueued,
    Msg::DirectResumed,
    Msg::DirectRetried,
    Msg::DirectHandedOff,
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
    fn both_languages_carry_the_same_placeholders() {
        // A sentence that takes a count, a mode or a moment takes it in both
        // languages: a placeholder left out of one would print its braces, or
        // drop the fact the sentence exists to say.
        fn placeholders(text: &str) -> Vec<&str> {
            let mut found: Vec<&str> = text
                .split('{')
                .skip(1)
                .filter_map(|rest| rest.split_once('}').map(|(name, _)| name))
                .collect();
            found.sort_unstable();
            found
        }
        for &m in ALL {
            assert_eq!(
                placeholders(text(m, Lang::Es)),
                placeholders(text(m, Lang::En)),
                "{m:?}"
            );
        }
        assert_eq!(
            placeholders(text(Msg::FullGrantedMany, Lang::Es)),
            ["kinds", "n"]
        );
    }

    // Scenario: Ningún mensaje nombra el nodo con otra palabra
    #[test]
    fn what_hangs_from_an_agent_has_one_name_in_the_terminal_too() {
        // The same rule the desktop's catalog is held to (flota-en-arbol D2):
        // no message of the shell, and no description of its palette, names a
        // configuration «suscripción», «perfil», «cuenta» or «vínculo» — nor
        // subscription, profile, account or link.
        fn words(text: &str) -> Vec<String> {
            let mut plain = String::new();
            let mut depth = 0usize;
            for c in text.chars() {
                match c {
                    '{' => depth += 1,
                    '}' => depth = depth.saturating_sub(1),
                    // What is between backticks is typed, not said: `link` is
                    // a verb of the contract, and it stays one.
                    _ if depth == 0 => plain.push(c),
                    _ => {}
                }
            }
            let mut said = String::new();
            for (index, part) in plain.split('`').enumerate() {
                if index % 2 == 0 {
                    said.push_str(part);
                    said.push(' ');
                }
            }
            said.to_lowercase()
                .split(|c: char| !c.is_alphabetic())
                .filter(|word| !word.is_empty())
                .map(str::to_string)
                .collect()
        }
        fn old_es(word: &str) -> bool {
            word.starts_with("suscrip")
                || matches!(word, "perfil" | "perfiles" | "cuentas")
                || word.contains("vincul")
                || word.contains("víncul")
        }
        fn old_en(word: &str) -> bool {
            word.starts_with("subscri")
                || matches!(
                    word,
                    "profile" | "profiles" | "accounts" | "link" | "links" | "linked" | "linking"
                )
        }
        // What else those words name in the terminal: the mesh of the person's
        // own machines, which a machine is linked to; and «cuenta»/"account" in
        // the singular, which is the kind of access of a configuration.
        const OTHER_THINGS: &[Msg] = &[
            Msg::IdentityNotLinked,
            Msg::IdentityGestureHint,
            Msg::IdentityNotConfigured,
        ];
        let mut offenders = Vec::new();
        for &msg in ALL {
            if OTHER_THINGS.contains(&msg) {
                continue;
            }
            for (lang, is_old) in [
                (Lang::Es, old_es as fn(&str) -> bool),
                (Lang::En, old_en as fn(&str) -> bool),
            ] {
                if let Some(word) = words(text(msg, lang)).into_iter().find(|w| is_old(w)) {
                    offenders.push(format!(
                        "{msg:?} in {lang:?} says «{word}»: {}",
                        text(msg, lang)
                    ));
                }
            }
        }
        for entry in crate::shell::palette::ENTRIES {
            // The verbs that link THIS MACHINE to the mesh keep their word, and
            // so does the Forge profile, which is another thing altogether.
            if entry.name.starts_with("identity") || entry.name == "forge" {
                continue;
            }
            for (lang, is_old) in [
                (Lang::Es, old_es as fn(&str) -> bool),
                (Lang::En, old_en as fn(&str) -> bool),
            ] {
                if let Some(word) = words(entry.desc(lang)).into_iter().find(|w| is_old(w)) {
                    offenders.push(format!(
                        "palette `{}` in {lang:?} says «{word}»: {}",
                        entry.name,
                        entry.desc(lang)
                    ));
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "a message of the terminal names a configuration with another word:\n{}",
            offenders.join("\n")
        );
        // And the one word is the one it says.
        assert_eq!(text(Msg::LinkTitle, Lang::Es), "Nueva configuración");
        assert_eq!(text(Msg::LinkTitle, Lang::En), "New configuration");
        assert_eq!(text(Msg::FleetConfigAccount, Lang::Es), "cuenta");
    }

    #[test]
    fn language_resolves_from_locale() {
        assert_eq!(Lang::from_locale(Some("en_US.UTF-8")), Lang::En);
        assert_eq!(Lang::from_locale(Some("es_CL.UTF-8")), Lang::Es);
        assert_eq!(Lang::from_locale(None), Lang::Es);
    }
}
