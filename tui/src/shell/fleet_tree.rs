// SPDX-License-Identifier: Apache-2.0

//! From the flat fleet listing to a tree that can be read (flota-en-arbol
//! design D9): each installed agent with its configurations under it, then
//! the agents that are not installed, then the configurations whose agent the
//! catalog does not know.
//!
//! Pure, and shared by the two faces of the terminal: the Fleet view of the
//! shell and the human output of `meltemi fleet` draw the same tree, so they
//! cannot disagree about what hangs from what. The desktop builds the same
//! shape in `desktop/ui/src/lib/fleet-tree.ts` — TypeScript and Rust share no
//! function — and the rules below are the ones that module states.

use meltemi_proto::{FleetInstallState, FleetProfileOrigin};

use crate::shell::live::FleetRow;

/// An agent of the catalog with the configurations that run it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentNode<'a> {
    pub agent: &'a FleetRow,
    /// Whether its CLI is on this machine. An agent that is not installed is
    /// only in sight when it has configurations, which must not be hidden.
    pub installed: bool,
    /// Its own configurations, by name. The default one is not a row of the
    /// catalog: it is the agent itself, and is drawn from it.
    pub configs: Vec<&'a FleetRow>,
}

impl AgentNode<'_> {
    /// How many configurations the agent has, the default one included.
    #[must_use]
    pub fn configurations(&self) -> usize {
        self.configs.len() + usize::from(self.installed)
    }
}

/// The fleet, as every surface of the terminal draws it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FleetTree<'a> {
    /// The agents in sight, in the order of the catalog.
    pub agents: Vec<AgentNode<'a>>,
    /// The agents whose CLI is not on this machine, in the order of the catalog.
    pub absent: Vec<&'a FleetRow>,
    /// The configurations whose agent is not in the catalog, by name.
    pub orphans: Vec<&'a FleetRow>,
}

impl FleetTree<'_> {
    /// How many agents have their CLI on this machine.
    #[must_use]
    pub fn installed(&self) -> usize {
        self.agents.iter().filter(|node| node.installed).count()
    }
}

/// Whether the agent's CLI is on this machine (design D6). `not_detected` and
/// `cli_missing` are the two states of an agent that is not there; a missing
/// adapter or a script that cannot be launched are things the person has and
/// can fix. A row without a state goes by whether its binary was found.
#[must_use]
pub fn is_installed(row: &FleetRow) -> bool {
    match row.install_state {
        Some(FleetInstallState::NotDetected | FleetInstallState::CliMissing) => false,
        Some(_) => true,
        None => row.detected,
    }
}

/// Whether a session can be started with the agent right now.
#[must_use]
pub fn is_ready(row: &FleetRow) -> bool {
    match row.install_state {
        Some(state) => state == FleetInstallState::Ready,
        None => row.detected,
    }
}

/// Whether a configuration was written by somebody, in a file of theirs,
/// rather than created from Meltemi. One whose daemon does not say is taken
/// for Meltemi's own, which is what every link was before origins existed.
#[must_use]
pub fn is_hand_written(row: &FleetRow) -> bool {
    !matches!(row.origin, None | Some(FleetProfileOrigin::Managed))
}

fn by_name(a: &&FleetRow, b: &&FleetRow) -> std::cmp::Ordering {
    a.name
        .to_lowercase()
        .cmp(&b.name.to_lowercase())
        .then_with(|| a.id.cmp(&b.id))
}

/// Builds the tree. Agents keep the order they arrive in — the catalog already
/// decided it — and configurations go by name, the only stable thing the
/// person controls. Nothing is dropped.
#[must_use]
pub fn build(rows: &[FleetRow]) -> FleetTree<'_> {
    let catalog: Vec<&FleetRow> = rows.iter().filter(|row| !row.profile).collect();
    let mut tree = FleetTree::default();
    for agent in &catalog {
        let mut configs: Vec<&FleetRow> = rows
            .iter()
            .filter(|row| row.profile && row.underlying_agent.as_deref() == Some(agent.id.as_str()))
            .collect();
        configs.sort_by(by_name);
        let installed = is_installed(agent);
        if installed || !configs.is_empty() {
            tree.agents.push(AgentNode {
                agent,
                installed,
                configs,
            });
        } else {
            tree.absent.push(agent);
        }
    }
    tree.orphans = rows
        .iter()
        .filter(|row| {
            row.profile
                && !row
                    .underlying_agent
                    .as_deref()
                    .is_some_and(|under| catalog.iter().any(|agent| agent.id == under))
        })
        .collect();
    tree.orphans.sort_by(by_name);
    tree
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str, state: FleetInstallState) -> FleetRow {
        FleetRow {
            id: id.into(),
            name: format!("Agent {id}"),
            level: 1,
            verified_level: None,
            verified_version: None,
            detected: state == FleetInstallState::Ready,
            binary_path: None,
            configured: false,
            custom: false,
            profile: false,
            origin: None,
            underlying_agent: None,
            install_state: Some(state),
            layers: Vec::new(),
            remedy: None,
            legal_note: None,
        }
    }

    fn config(id: &str, name: &str, under: &str, origin: FleetProfileOrigin) -> FleetRow {
        FleetRow {
            name: name.into(),
            profile: true,
            origin: Some(origin),
            underlying_agent: Some(under.into()),
            ..agent(id, FleetInstallState::Ready)
        }
    }

    fn names(rows: &[&FleetRow]) -> Vec<String> {
        rows.iter().map(|row| row.id.clone()).collect()
    }

    #[test]
    fn each_agent_is_followed_by_its_own_configurations_by_name() {
        // Scenario: Las configuraciones se leen bajo su agente
        let rows = vec![
            agent("zeta", FleetInstallState::Ready),
            agent("alfa", FleetInstallState::AdapterMissing),
            config("trabajo", "Trabajo", "zeta", FleetProfileOrigin::Managed),
            config("personal", "personal", "alfa", FleetProfileOrigin::Managed),
            config("equipo-b", "equipo-b", "zeta", FleetProfileOrigin::User),
        ];
        let tree = build(&rows);
        // The catalog's order, not the alphabet's.
        assert_eq!(
            tree.agents
                .iter()
                .map(|node| node.agent.id.as_str())
                .collect::<Vec<_>>(),
            ["zeta", "alfa"]
        );
        // By name, whatever the case: `equipo-b` before `Trabajo`.
        assert_eq!(names(&tree.agents[0].configs), ["equipo-b", "trabajo"]);
        assert_eq!(names(&tree.agents[1].configs), ["personal"]);
        // The default counts: it is the first configuration of every agent
        // that is there.
        assert_eq!(tree.agents[0].configurations(), 3);
        assert_eq!(tree.agents[1].configurations(), 2);
        assert_eq!(tree.installed(), 2);
        assert!(tree.absent.is_empty() && tree.orphans.is_empty());
        assert!(is_hand_written(tree.agents[0].configs[0]));
        assert!(!is_hand_written(tree.agents[0].configs[1]));
    }

    #[test]
    fn what_is_not_installed_is_gathered_and_what_can_be_fixed_stays_in_sight() {
        // Scenario: Lo no instalado ocupa una línea hasta que se despliega
        let rows = vec![
            agent("gone-1", FleetInstallState::NotDetected),
            agent("here", FleetInstallState::Ready),
            agent("half", FleetInstallState::AdapterMissing),
            agent("shim", FleetInstallState::NotLaunchable),
            agent("gone-2", FleetInstallState::CliMissing),
        ];
        let tree = build(&rows);
        assert_eq!(
            tree.agents
                .iter()
                .map(|node| node.agent.id.as_str())
                .collect::<Vec<_>>(),
            ["here", "half", "shim"]
        );
        assert_eq!(names(&tree.absent), ["gone-1", "gone-2"]);
        assert_eq!(tree.installed(), 3);
        assert!(is_ready(tree.agents[0].agent) && !is_ready(tree.agents[1].agent));
    }

    #[test]
    fn nothing_is_dropped_when_an_agent_is_missing_or_unknown() {
        let rows = vec![
            agent("here", FleetInstallState::Ready),
            agent("gone", FleetInstallState::NotDetected),
            agent("away", FleetInstallState::NotDetected),
            config("cliente", "Cliente", "gone", FleetProfileOrigin::Managed),
            config("fantasma", "fantasma", "nobody", FleetProfileOrigin::User),
        ];
        let tree = build(&rows);
        // An agent without its CLI that has configurations stays in sight with
        // them, and has no default: there is no CLI to have a folder.
        let gone = &tree.agents[1];
        assert_eq!(gone.agent.id, "gone");
        assert!(!gone.installed);
        assert_eq!(names(&gone.configs), ["cliente"]);
        assert_eq!(gone.configurations(), 1);
        assert_eq!(names(&tree.absent), ["away"]);
        // A configuration whose agent the catalog does not know is listed apart.
        assert_eq!(names(&tree.orphans), ["fantasma"]);
        assert_eq!(tree.installed(), 1);
    }

    #[test]
    fn a_row_without_a_state_goes_by_whether_its_binary_was_found() {
        let found = FleetRow {
            install_state: None,
            detected: true,
            ..agent("a", FleetInstallState::Ready)
        };
        let missing = FleetRow {
            install_state: None,
            detected: false,
            ..agent("b", FleetInstallState::Ready)
        };
        assert!(is_installed(&found) && is_ready(&found));
        assert!(!is_installed(&missing) && !is_ready(&missing));
        let rows = [found, missing];
        let tree = build(&rows);
        assert_eq!(tree.agents.len(), 1);
        assert_eq!(names(&tree.absent), ["b"]);
    }
}
