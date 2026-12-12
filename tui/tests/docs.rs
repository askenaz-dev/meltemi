// SPDX-License-Identifier: Apache-2.0

//! Documentation lint (documentacion-inicial): the root README and the `docs/`
//! skeleton must be present with their sections, internal links must resolve,
//! the generated CLI reference must be fresh, and the quickstart's scriptable
//! steps must run against the real built binary.
//!
//! Reads the repository's own static docs and runs the built `meltemi` binary;
//! it is a docs/pipeline lint, not an agent e2e.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The workspace root (this crate lives at `<root>/tui`).
fn repo_root() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dir.pop(); // <root>
    dir
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|_| panic!("missing doc: {rel}"))
}

fn norm(s: &str) -> String {
    s.replace("\r\n", "\n")
}

#[test]
fn readme_and_docs_are_present_with_their_sections() {
    // Scenario: Primer contacto completo
    // README explains what/status/how.
    let root = repo_root();
    let readme = read(&root, "README.md");
    for section in ["## What it is", "## Status", "## Install", "## First step"] {
        assert!(readme.contains(section), "README missing `{section}`");
    }
    assert!(
        readme.contains("LEEME.md"),
        "README links its Spanish mirror"
    );
    // No third-party product names in the public README (only open standards).
    let lower = readme.to_ascii_lowercase();
    assert!(
        !lower.contains("claude") && !lower.contains("gemini") && !lower.contains("copilot"),
        "the public README must not name third-party products"
    );

    // The docs skeleton is present.
    for doc in [
        "LEEME.md",
        "docs/quickstart.md",
        "docs/arquitectura.md",
        "docs/metodo-sdd.md",
        "docs/accesibilidad.md",
        "docs/plataformas.md",
        "docs/agentes.md",
        "docs/referencia-cli.md",
        "docs/acceso-remoto.md",
    ] {
        assert!(root.join(doc).is_file(), "missing doc: {doc}");
    }
}

// Scenario: Los cuatro cuadrantes usan el mismo camino
// Scenario: La malla del usuario no es una dependencia de Meltemi
// Scenario: Lo de fase 3 está anotado y no prometido
#[test]
fn the_rendezvous_pattern_is_documented_with_its_boundary() {
    let doc = read(&repo_root(), "docs/acceso-remoto.md");
    // Prose wraps: a sentence split across lines is the same sentence, so the
    // whitespace is normalised before any phrase is looked for.
    let lower = doc
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    // The bridge: the last metre, with its exact command.
    assert!(
        doc.contains("meltemi bridge") && lower.contains("último metro"),
        "the bridge is documented as the last metre, with its command"
    );

    // Both ends dial OUT — the rule that makes the four quadrants one path.
    assert!(
        lower.contains("hacia afuera"),
        "the rule is stated: nobody receives connections"
    );
    for quadrant in ["En casa | Fuera", "Fuera | En casa", "Fuera | Fuera"] {
        assert!(
            doc.contains(quadrant),
            "the quadrant `{quadrant}` is covered by the same path"
        );
    }
    // And the cost of the rendezvous is said, not hidden.
    assert!(
        lower.contains("apagado significa sin acceso remoto"),
        "the availability cost of the rendezvous is declared"
    );

    // The user-facing guide describes the transport boundary; licences and
    // comparisons of optional mesh products belong to their own documentation.
    assert!(
        lower.contains("byo-network") && lower.contains("infraestructura del usuario"),
        "the optional mesh belongs to the user"
    );
    assert!(
        lower.contains("no se empaqueta") || lower.contains("no es dependencia"),
        "the boundary is explicit: none of that infrastructure is Meltemi's"
    );
    assert!(
        lower.contains("no exige cuenta ni red"),
        "compiling and testing Meltemi needs no account and no network"
    );

    // The user's mesh identity is DOCUMENTED AS BUILT, with the boundary that
    // makes it legal: read from the user's own client, never issued, never
    // executed, and presence that controls nothing (identidad-propia 4.1).
    let identity = doc
        .split("## Identidad: la de tu malla")
        .nth(1)
        .expect("the identity section exists")
        .split("\n## ")
        .next()
        .expect("the section has an end");
    let identity_lower = identity
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        identity_lower.contains("no tiene cuentas"),
        "the section opens by saying Meltemi has no accounts"
    );
    assert!(
        identity.contains("[identity]") && identity_lower.contains("de usuario"),
        "the table is documented as user scope"
    );
    assert!(
        identity_lower.contains("se ignora con diagnóstico"),
        "and a project's table is said to be ignored, with its diagnostic"
    );
    assert!(
        identity.contains("status --json") && identity_lower.contains("solo lectura"),
        "the one read-only invocation is named"
    );
    for forbidden in ["`up`", "`login`", "`logout`"] {
        assert!(
            identity.contains(forbidden),
            "the verbs the daemon never runs are named: {forbidden}"
        );
    }
    assert!(
        identity_lower.contains("tiempo límite"),
        "the read has a deadline and the page says so"
    );
    assert!(
        identity_lower.contains("presencia no es control"),
        "presence is declared read-only: knowing a machine is online opens nothing"
    );
    for reason in ["not_configured", "client_missing", "not_linked"] {
        assert!(
            identity.contains(reason),
            "the three refusals ask three remedies and are named: {reason}"
        );
    }
    assert!(
        identity.contains("identity-link") && identity_lower.contains("jamás ejecuta"),
        "the gesture is composed and never run by the daemon"
    );
    assert!(
        identity_lower.contains("--exec") && identity_lower.contains("heredadas"),
        "and running it is the user's own binary with stdio inherited"
    );
    // The field verification that is still pending is written as pending, with
    // the version the shape was read against. An honest page over a tidy one.
    assert!(
        identity_lower.contains("pendiente") && identity.contains("v1.102.5"),
        "the pending field check names the version the type was read at"
    );

    // The machine selector is DOCUMENTED AS BUILT too, with the boundaries that
    // keep it legal: user scope, no key material, nothing that polls, and no
    // aggregation across machines (maquinas-remotas 4.1).
    let machines = doc
        .split("## Tus máquinas, con nombre")
        .nth(1)
        .expect("the machines section exists")
        .split("\n## ")
        .next()
        .expect("the section has an end");
    let machines_lower = machines
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        machines.contains("[[client.machines]]") && machines_lower.contains("de usuario"),
        "the list is documented as user scope"
    );
    assert!(
        machines_lower.contains("sin material de claves"),
        "and as carrying no key material"
    );
    assert!(
        machines.contains("~/.ssh/config"),
        "with the place that data actually lives"
    );
    assert!(
        machines_lower.contains("rehúsa la máquina entera"),
        "writing one is refused loudly rather than ignored"
    );
    assert!(
        machines_lower.contains("cambiar de máquina es reconectar"),
        "switching is reconnecting, not restarting"
    );
    assert!(
        machines_lower.contains("trabajo sin guardar"),
        "and the unsaved-work guard is named"
    );
    assert!(
        machines_lower.contains("no arranca nada"),
        "testing a machine starts nothing"
    );
    assert!(
        machines_lower.contains("nunca de fondo"),
        "presence is read on demand and never polled"
    );
    assert!(
        machines_lower.contains("no dice que allí corra"),
        "and presence is not a promise about a daemon"
    );
    assert!(
        machines_lower.contains("no se agregan sesiones de máquinas distintas"),
        "the guide does not promise an aggregate across machines"
    );
    // The CLI's own limit is written where somebody would look for it, instead
    // of being discovered by trying.
    assert!(
        machines_lower.contains("lista y no cambia"),
        "the CLI lists and does not switch, and says so"
    );

    // Product availability replaces internal phase/design notes. The companion
    // exists in source, while the release workflow does not distribute an APK.
    let mobile = doc
        .split("## El compañero móvil")
        .nth(1)
        .expect("the mobile companion has its own section")
        .split("\n## ")
        .next()
        .unwrap_or_default();
    let mobile_lower = mobile.to_lowercase();
    assert!(mobile.contains("Android"), "the current platform is named");
    assert!(
        mobile_lower.contains("no distribuye") && mobile.contains("APK"),
        "source availability is not presented as a published installer"
    );
    assert!(mobile.contains("No hay distribución iOS publicada"));
    assert!(mobile_lower.contains("no mantiene el socket"));
    assert!(
        mobile.contains("authorized_keys"),
        "the public-key setup is actionable"
    );
}

#[test]
fn the_remote_access_frontier_is_documented() {
    // Scenario: La frontera está documentada como postura
    // Scenario: Propuesta de push sin túnel se rechaza
    let doc = read(&repo_root(), "docs/acceso-remoto.md").to_ascii_lowercase();
    // The frontier: remote control requires a live tunnel.
    assert!(
        doc.contains("túnel vivo"),
        "the live-tunnel requirement is declared"
    );
    // The three remote verbs are named.
    for verb in ["monitorear", "aprobar", "dirigir"] {
        assert!(doc.contains(verb), "the `{verb}` remote verb is documented");
    }
    // The guide explains the actual boundary rather than the contribution
    // process for a hypothetical future exception to the constitution.
    assert!(doc.contains("postura de privacidad"));
    assert!(doc.contains("daemon sin puertos de red"));
    assert!(doc.contains("ni ofrece un relé"));
    assert!(doc.contains("sin conexión no hay control"));
}

/// A document with its line breaks and runs of spaces folded, lowercased: a
/// sentence wrapped across lines is still the same sentence.
fn flat(rel: &str) -> String {
    read(&repo_root(), rel)
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

// Scenario: El PC Windows servido está documentado con lo no medido
#[test]
fn the_served_windows_pc_is_documented_with_what_is_not_measured() {
    let doc = read(&repo_root(), "docs/acceso-remoto.md");
    for step in [
        "Add-WindowsCapability -Online -Name OpenSSH.Server",
        "Start-Service sshd",
        "ssh <tu-pc> meltemi bridge",
        "ssh -t <tu-pc> meltemi",
    ] {
        assert!(doc.contains(step), "the served PC documents `{step}`");
    }
    let flat = flat("docs/acceso-remoto.md");
    assert!(flat.contains("**medido**"), "what is measured is said");
    assert!(
        flat.contains("**no medido**: el tramo a través de un `sshd` real de windows"),
        "and what is not"
    );
}

// Scenario: El teléfono de hoy está documentado con sus límites
#[test]
fn todays_phone_is_documented_with_its_limits() {
    let flat = flat("docs/acceso-remoto.md");
    assert!(
        flat.contains("## desde el teléfono, hoy"),
        "its own section"
    );
    // The verbs without the TUI (verbos-del-agent-boss), the TUI over `ssh -t`
    // with its floor, and the bell.
    assert!(flat.contains("ssh <tu-pc> meltemi approve perm-3"));
    assert!(flat.contains("ssh -t <tu-pc> meltemi"));
    assert!(flat.contains("80×24"), "the minimum size is stated");
    assert!(flat.contains("meltemi_bell=1"), "the bell is named");
    // And what there is not.
    assert!(
        flat.contains("no hay push sin conexión"),
        "no push without a connection"
    );
}

// Scenario: Cada espera tiene su ajuste y su valor
#[test]
fn every_wait_has_its_setting_and_its_default() {
    let doc = read(&repo_root(), "docs/acceso-remoto.md");
    for row in [
        "| `[permissions] wait` | `\"while-connected\"` |",
        "| `[permissions] implement-wait` | `30` |",
        "| `[permissions] no-client-grace` | `30` |",
        "| `[sessions] idle-timeout` | `900` |",
        "| `[sessions] max-idle` | `3` |",
        "| `[sessions] lever-wait` | `30` |",
    ] {
        assert!(doc.contains(row), "the waits table has `{row}`");
    }
}

// Scenario: Plataformas y el helper dicen lo mismo
#[test]
fn the_platforms_page_and_the_tunnel_helper_agree() {
    let doc = read(&repo_root(), "docs/plataformas.md");
    // The advice that contradicted the helper is gone…
    assert!(
        !doc.contains(
            "Forward the Unix socket
(`ssh -L`), then point the client"
        ),
        "the old -L-only advice"
    );
    // …and each end says what it runs.
    let flat = flat("docs/plataformas.md");
    assert!(flat.contains("`meltemi tunnel <user@host>` prints the `ssh -r` command"));
    assert!(flat.contains("`ssh -l <local.sock>:<daemon.sock> <host>`"));
    assert!(flat.contains("`ssh <pc> meltemi bridge`"));
    assert!(
        flat.contains("`meltemi_start_here=1`"),
        "the start flag is documented"
    );
}

// Scenario: Las carpetas de cada plataforma
// Scenario: La guía coincide con el código
#[test]
fn the_platforms_page_names_the_folders_the_code_resolves() {
    use meltemi_client::paths;

    let bs = char::from(92u8);
    let guide = norm(&read(&repo_root(), "docs/plataformas.md"));
    let section = guide
        .split("## Data paths")
        .nth(1)
        .expect("a `Data paths` section")
        .split("\n## ")
        .next()
        .unwrap_or_default();

    // The guide names the data and the configuration folder of the three platforms…
    let named = [
        format!("%APPDATA%{bs}meltemi{bs}data"),
        format!("%APPDATA%{bs}meltemi{bs}config"),
        "~/Library/Application Support/meltemi".to_string(),
        "$XDG_DATA_HOME/meltemi".to_string(),
        "~/.local/share/meltemi".to_string(),
        "$XDG_CONFIG_HOME/meltemi".to_string(),
        "~/.config/meltemi".to_string(),
    ];
    for folder in &named {
        assert!(
            section.contains(folder.as_str()),
            "the guide does not name {folder}"
        );
    }
    assert!(
        !section.contains("LOCALAPPDATA"),
        "the daemon does not use the local profile"
    );

    // …and the ones the code resolves on THIS platform are those.
    if std::env::var_os(paths::ENV_DATA_DIR).is_some()
        || std::env::var_os(paths::ENV_CONFIG_DIR).is_some()
    {
        eprintln!("the folders are overridden by the environment: the defaults are not under test");
        return;
    }
    let (data, config) = (paths::data_dir(), paths::config_dir());
    if cfg!(windows) {
        assert!(
            data.ends_with("meltemi/data") && config.ends_with("meltemi/config"),
            "windows folders: {data:?}, {config:?}"
        );
        assert!(
            data.components().any(|c| c.as_os_str() == "Roaming"),
            "the data folder is in the roaming profile: {data:?}"
        );
    } else if cfg!(target_os = "macos") {
        assert_eq!(data, config, "macOS keeps both in one folder");
        assert!(
            data.ends_with("Library/Application Support/meltemi"),
            "macOS folder: {data:?}"
        );
    } else {
        let xdg = |var: &str, home_relative: &str, got: &Path| match std::env::var_os(var)
            .filter(|v| !v.is_empty())
        {
            Some(base) => assert_eq!(got, Path::new(&base).join("meltemi")),
            None => assert!(got.ends_with(home_relative), "linux folder: {got:?}"),
        };
        xdg("XDG_DATA_HOME", ".local/share/meltemi", &data);
        xdg("XDG_CONFIG_HOME", ".config/meltemi", &config);
    }
}

// Scenario: El smoke dice qué se midió y qué no
#[test]
fn the_tunnel_smoke_says_what_was_measured_and_what_was_not() {
    let smoke = read(&repo_root(), "docs/qa/2026-09-25-acceso-por-tunel-smoke.md");
    // Dated, with the platform and the binaries it measured.
    assert!(smoke.contains("**Fecha**: 2026-09-25"), "dated");
    assert!(smoke.contains("Windows 11"), "the platform");
    assert!(smoke.contains("`meltemi` 0.1.1"), "the version");
    // What was measured…
    assert!(smoke.contains("## Qué se midió"), "a measured part");
    assert!(
        smoke.contains("`exit 10` en 34 ms"),
        "the refusal, measured"
    );
    // …and every leg not measured, pending with what it needs.
    assert!(
        smoke.contains("| Tramo | Estado | Qué falta |"),
        "the pending legs"
    );
    for leg in [
        "GUI y TUI contra un daemon macOS/Linux reenviado",
        "`ssh <pc> meltemi bridge` a través de un `sshd` real de Windows",
    ] {
        let row = smoke
            .lines()
            .find(|line| line.contains(leg))
            .unwrap_or_else(|| panic!("the smoke lists `{leg}`"));
        assert!(row.contains("**pendiente**"), "{row}");
    }
}

// Scenario: La documentación no promete lo no medido
#[test]
fn the_remote_access_page_does_not_promise_what_is_not_measured() {
    let doc = read(&repo_root(), "docs/acceso-remoto.md");
    let flat = flat("docs/acceso-remoto.md");
    // The frontier's claim is what is expected, pointing at what is measured.
    assert!(
        !flat.contains("con el túnel establecido, funciona todo"),
        "the unconditional claim is gone"
    );
    assert!(
        flat.contains("prueba tu recorrido completo")
            && flat.contains("las pruebas locales no lo sustituyen"),
        "the guide requires checking the actual route instead of a blanket guarantee"
    );
    assert!(
        doc.contains("(qa/2026-09-25-acceso-por-tunel-smoke.md)"),
        "and where it is measured"
    );
}

// Scenario: La receta de aprobar desde el teléfono está documentada
#[test]
fn the_phone_approval_recipe_is_documented() {
    let doc = read(&repo_root(), "docs/acceso-remoto.md");
    // The recipe itself, as the commands a phone's terminal app runs.
    for line in [
        "ssh <tu-pc> meltemi permissions",
        "ssh <tu-pc> meltemi approve perm-3",
        "ssh <tu-pc> meltemi watch <sesión>",
    ] {
        assert!(doc.contains(line), "the recipe runs `{line}`");
    }
    let flat = doc
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    // No tunnel is needed for it, and nothing decides in bulk.
    assert!(
        flat.contains("no hace falta túnel"),
        "the route needs no tunnel"
    );
    assert!(flat.contains("nunca en bloque"), "one request at a time");
    // Where the rest of a request is, since the queue carries tool and title.
    assert!(
        flat.contains("meltemi log <sesión>"),
        "the record has the full call"
    );
}

#[test]
fn the_git_bash_gotcha_is_documented() {
    // Scenario: La trampa de git-bash documentada
    // the H6 finding with remedy.
    let notes = read(&repo_root(), "docs/plataformas.md");
    assert!(
        notes.contains("MELTEMI_ENDPOINT"),
        "the mangled var is named"
    );
    assert!(
        notes.contains("MSYS_NO_PATHCONV"),
        "the remedy for the git-bash mangling is documented"
    );
}

#[test]
fn the_cli_reference_is_generated_and_fresh() {
    // Scenario: Referencia nunca desincronizada
    // the committed reference must
    // equal what the generator produces from the grammar.
    // Scenario: La referencia es la enumeración autoritativa
    let committed = read(&repo_root(), "docs/referencia-cli.md");
    let generated = meltemi::cli::reference();
    assert_eq!(
        norm(&committed),
        norm(&generated),
        "docs/referencia-cli.md is stale; regenerate with \
         `cargo run --example gen_cli_ref > docs/referencia-cli.md`"
    );
}

#[test]
fn the_captures_the_site_copies_are_well_formed_svg() {
    // meltemi-web copies docs/media/ into the site as is (docs/ux/capturas.md).
    // XML forbids `--` inside a comment, and a browser renders nothing for an
    // SVG that is not well-formed, so one stray `--` costs the site its figure.
    let media = repo_root().join("docs/media");
    let mut problems = Vec::new();
    let mut checked = 0;
    for entry in std::fs::read_dir(&media).expect("docs/media exists") {
        let path = entry.expect("readable entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("svg") {
            continue;
        }
        checked += 1;
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let svg = std::fs::read_to_string(&path).expect("readable svg");
        if !svg.trim_start().starts_with("<svg") || !svg.trim_end().ends_with("</svg>") {
            problems.push(format!("{name}: not a single <svg> root element"));
        }
        let mut rest = svg.as_str();
        while let Some(start) = rest.find("<!--") {
            let after = &rest[start + 4..];
            let Some(end) = after.find("-->") else {
                problems.push(format!("{name}: a comment is never closed"));
                break;
            };
            let body = &after[..end];
            if body.contains("--") || body.ends_with('-') {
                problems.push(format!("{name}: `--` inside the comment `{}`", body.trim()));
            }
            rest = &after[end + 3..];
        }
    }
    assert!(checked > 0, "docs/media holds no SVG capture to check");
    assert!(
        problems.is_empty(),
        "docs/media captures are not well-formed:\n{}",
        problems.join("\n")
    );
}

#[test]
fn the_terminal_capture_carries_the_brands_colours() {
    // Scenario: La captura muestra los colores
    //
    // The capture is generated with a 24-bit terminal (capture_svg), so what
    // the TUI emphasises is a block in the brand's blue with bold text, written
    // as attributes the site renders without a stylesheet of its own. The well
    // formedness half of the scenario is the test above, over every capture.
    let svg = read(&repo_root(), "docs/media/tui-sessions.svg");
    let accent_blocks = svg.matches("<rect fill=\"#2563eb\"").count();
    assert!(
        accent_blocks > 0,
        "the emphasised runs are blocks in the brand's blue (#2563eb)"
    );
    assert!(
        svg.contains("font-weight=\"700\""),
        "and their text is bold"
    );
}

#[test]
fn both_readmes_carry_the_ci_licence_and_release_badges() {
    // antes-de-anunciar design D2: in the READMEs, never on the site, which
    // keeps no external origins.
    for doc in ["README.md", "LEEME.md"] {
        let text = read(&repo_root(), doc);
        for (what, link) in [
            ("CI", "actions/workflows/ci.yml/badge.svg"),
            ("licence", "img.shields.io/badge/license-Apache--2.0"),
            (
                "latest release",
                "img.shields.io/github/v/release/askenaz-dev/meltemi",
            ),
        ] {
            assert!(text.contains(link), "{doc} lacks the {what} badge");
        }
    }
}

#[test]
fn the_faq_starts_with_the_diagnosis() {
    // Scenario: Lo primero que pide la FAQ es el diagnóstico
    let faq = read(&repo_root(), "docs/faq.md");
    let first = faq
        .split("\n## ")
        .nth(1)
        .expect("the FAQ has a first question");
    assert!(
        first.contains("meltemi doctor"),
        "the first answer sends to the diagnosis: {first}"
    );
    let bug = read(&repo_root(), ".github/ISSUE_TEMPLATE/bug.md");
    assert!(
        bug.contains("meltemi doctor"),
        "and the bug template asks for it"
    );
}

#[test]
fn the_faq_answers_what_is_asked_first() {
    // Scenario: Cada pregunta tiene su respuesta
    let faq = read(&repo_root(), "docs/faq.md");
    for question in [
        "## The fleet says my agent is not launchable",
        "## The command line denies every permission",
        "## How do I use Meltemi from another machine?",
        "## The session ended without saying anything",
        "## The agent edited files without asking me",
        "## The installer warns that it is not signed",
        "## Where are my data and my logs?",
    ] {
        assert!(faq.contains(question), "the FAQ lacks `{question}`");
    }
    for doc in ["README.md", "LEEME.md", "docs/quickstart.md"] {
        assert!(
            read(&repo_root(), doc).contains("faq.md"),
            "{doc} does not link the FAQ"
        );
    }
}

/// Public product guides only. Contributor notes, QA and research are not translation targets.
const USER_GUIDES: &[(&str, &str, &str)] = &[
    (
        "quickstart.md",
        "docs/quickstart.md",
        "docs/es/quickstart.md",
    ),
    ("agentes.md", "docs/agentes.md", "docs/es/agentes.md"),
    (
        "actualizaciones.md",
        "docs/actualizaciones.md",
        "docs/es/actualizaciones.md",
    ),
    (
        "sesion-libre.md",
        "docs/sesion-libre.md",
        "docs/es/sesion-libre.md",
    ),
    (
        "metodo-sdd.md",
        "docs/metodo-sdd.md",
        "docs/es/metodo-sdd.md",
    ),
    ("harness.md", "docs/harness.md", "docs/es/harness.md"),
    (
        "local-models.md",
        "docs/local-models.md",
        "docs/es/local-models.md",
    ),
    (
        "acceso-remoto.md",
        "docs/en/acceso-remoto.md",
        "docs/acceso-remoto.md",
    ),
    (
        "accesibilidad.md",
        "docs/accesibilidad.md",
        "docs/es/accesibilidad.md",
    ),
    (
        "plataformas.md",
        "docs/plataformas.md",
        "docs/es/plataformas.md",
    ),
    (
        "referencia-cli.md",
        "docs/referencia-cli.md",
        "docs/es/referencia-cli.md",
    ),
    ("release.md", "docs/release.md", "docs/es/release.md"),
    (
        "versionado.md",
        "docs/versionado.md",
        "docs/es/versionado.md",
    ),
    ("faq.md", "docs/faq.md", "docs/es/faq.md"),
];

/// Heading structure outside code, and exact fenced examples including their language labels.
fn guide_structure(markdown: &str) -> (Vec<usize>, Vec<String>) {
    let mut headings = Vec::new();
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in markdown.lines() {
        if line.starts_with("```") {
            if let Some(mut block) = current.take() {
                block.push_str(line);
                blocks.push(block);
            } else {
                current = Some(format!("{line}\n"));
            }
        } else if let Some(block) = current.as_mut() {
            block.push_str(line);
            block.push('\n');
        } else {
            let level = line.chars().take_while(|c| *c == '#').count();
            if level > 0 && line.as_bytes().get(level) == Some(&b' ') {
                headings.push(level);
            }
        }
    }
    assert!(current.is_none(), "a guide leaves its code fence open");
    (headings, blocks)
}

#[test]
fn public_guides_have_real_english_and_spanish_twins() {
    // Scenario: Una persona cambia de idioma (docs-user-audit 1.2).
    let root = repo_root();
    let en_index = read(&root, "docs/README.md");
    let es_index = read(&root, "docs/es/README.md");
    for &(name, en_path, es_path) in USER_GUIDES {
        let en = norm(&read(&root, en_path));
        let es = norm(&read(&root, es_path));
        assert_ne!(en, es, "{name}: the twin must be a translation, not a copy");
        let (en_headings, en_blocks) = guide_structure(&en);
        let (es_headings, es_blocks) = guide_structure(&es);
        assert_eq!(en_headings.first(), Some(&1), "{en_path}: title");
        assert_eq!(es_headings.first(), Some(&1), "{es_path}: title");
        assert_eq!(
            en_headings, es_headings,
            "{name}: complete section structure"
        );
        assert_eq!(
            en_blocks, es_blocks,
            "{name}: command/output examples must stay exact"
        );
        assert!(
            es.contains("[English]("),
            "{es_path}: link to English source"
        );
        // The canonical CLI reference is generated; never edit it to add editorial material.
        if name != "referencia-cli.md" {
            assert!(
                en.contains("[Español]("),
                "{en_path}: link to Spanish source"
            );
        }
        assert!(en_index.contains(name), "English index omits {name}");
        assert!(es_index.contains(name), "Spanish index omits {name}");
        for path in [en_path, es_path] {
            let content = read(&root, path);
            let base = root.join(path);
            for target in markdown_link_targets(&content) {
                if target.starts_with("http") || target.starts_with('#') {
                    continue;
                }
                let file = target.split('#').next().unwrap_or(&target);
                assert!(
                    base.parent().unwrap().join(file).exists(),
                    "{path}: {target}"
                );
            }
        }
    }
}

#[test]
fn every_canonical_user_guide_is_in_the_bilingual_inventory() {
    let root = repo_root();
    let internal = [
        "README.md",
        "arquitectura.md",
        "conformidad-manual.md",
        "e2e-manual.md",
        "hito-v01.md",
        "paridad-nucleo.md",
        "plan-de-cambios.md",
        "plan-escritorio-multiagente.md",
        "politica-spdx.md",
        "prueba-de-uno.md",
        "verificacion-fase-0.md",
    ];
    let mut actual = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(root.join("docs")).expect("docs exists") {
        let entry = entry.expect("readable doc entry");
        if !entry.path().is_file() || entry.path().extension().is_none_or(|e| e != "md") {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !internal.contains(&name.as_str()) {
            actual.insert(name);
        }
    }
    let expected = USER_GUIDES
        .iter()
        .map(|(name, _, _)| name.to_string())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        actual, expected,
        "a new public guide needs its real language pair and index entry"
    );
    for locale in ["en", "es"] {
        for entry in std::fs::read_dir(root.join("docs").join(locale)).expect("locale folder") {
            let path = entry.expect("readable locale entry").path();
            if !path.is_file() || path.extension().is_none_or(|e| e != "md") {
                continue;
            }
            let relative = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            assert!(
                relative == "docs/es/README.md"
                    || USER_GUIDES
                        .iter()
                        .any(|(_, en, es)| *en == relative || *es == relative),
                "unclassified locale guide {relative}"
            );
        }
    }
}

#[test]
fn internal_doc_links_resolve() {
    // Docs lint: internal markdown links point at files that exist.
    let root = repo_root();
    let docs = [
        "README.md",
        "LEEME.md",
        "docs/quickstart.md",
        "docs/arquitectura.md",
        "docs/metodo-sdd.md",
        "docs/accesibilidad.md",
        "docs/plataformas.md",
        "docs/acceso-remoto.md",
        "docs/faq.md",
        "docs/prueba-de-uno.md",
        "docs/hito-v01.md",
        "docs/release.md",
    ];
    let mut problems = Vec::new();
    for doc in docs {
        let content = read(&root, doc);
        let base = root.join(doc);
        let base_dir = base.parent().unwrap();
        for target in markdown_link_targets(&content) {
            // Skip external links and pure anchors.
            if target.starts_with("http") || target.starts_with('#') {
                continue;
            }
            let path = target.split('#').next().unwrap_or(&target);
            if path.is_empty() {
                continue;
            }
            if !base_dir.join(path).exists() {
                problems.push(format!("{doc} -> `{target}` does not resolve"));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "broken internal links:\n{}",
        problems.join("\n")
    );
}

/// Extracts the targets of `[text](target)` markdown links.
fn markdown_link_targets(content: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let bytes = content.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b']'
            && i + 1 < bytes.len()
            && bytes[i + 1] == b'('
            && let Some(end) = content[i + 2..].find(')')
        {
            targets.push(content[i + 2..i + 2 + end].trim().to_string());
            i += 2 + end;
        }
        i += 1;
    }
    targets
}

/// The built `meltemi` binary next to the test executable.
fn meltemi_bin() -> PathBuf {
    let mut dir = std::env::current_exe().expect("current exe");
    dir.pop();
    if dir.ends_with("deps") {
        dir.pop();
    }
    dir.join(if cfg!(windows) {
        "meltemi.exe"
    } else {
        "meltemi"
    })
}

#[test]
fn the_quickstart_starts_at_the_release_and_not_at_the_compiler() {
    // Scenario: El quickstart no pide compilar
    let quickstart = read(&repo_root(), "docs/quickstart.md");
    for asked in ["cargo build", "[agent]", "command = ["] {
        assert!(
            !quickstart.contains(asked),
            "the quickstart asks for `{asked}`: building and hand-written agent \
             configuration belong to contributors, not to a first install"
        );
    }
    for needed in [
        "releases/latest/download/",
        "SHA256SUMS",
        "gh attestation verify",
        "meltemi fleet",
        "meltemi session",
    ] {
        assert!(
            quickstart.contains(needed),
            "the quickstart lacks `{needed}`"
        );
    }
    // Building from source stays documented, where contributors look.
    assert!(read(&repo_root(), "README.md").contains("Option B — from source"));
    assert!(read(&repo_root(), "CONTRIBUTING.md").contains("cargo build"));
}

#[test]
fn quickstart_local_steps_run_against_the_binary() {
    // Scenario: Quickstart en CI
    // the scriptable steps run against the real
    // binary and a divergent output fails.
    let bin = meltemi_bin();
    assert!(
        bin.exists(),
        "build the `meltemi` binary first (cargo test builds it)"
    );

    // `meltemi version` — local, prints a semver-shaped version, exit 0.
    let out = Command::new(&bin)
        .arg("version")
        .output()
        .expect("run version");
    assert!(out.status.success(), "`meltemi version` exits 0");
    let version = String::from_utf8_lossy(&out.stdout);
    assert!(
        version.trim().split('.').count() >= 2,
        "version looks like a version: {version:?}"
    );

    // `meltemi help` — local, lists the documented subcommands.
    let out = Command::new(&bin).arg("help").output().expect("run help");
    assert!(out.status.success(), "`meltemi help` exits 0");
    let help = String::from_utf8_lossy(&out.stdout);
    for verb in ["propose", "review", "implement", "archive"] {
        assert!(
            help.contains(verb),
            "help documents `{verb}`: divergence would fail here"
        );
    }
}

/// The fenced code of a markdown document, line by line.
fn fenced_lines(markdown: &str) -> Vec<String> {
    let mut inside = false;
    let mut lines = Vec::new();
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            inside = !inside;
            continue;
        }
        if inside {
            lines.push(line.trim().to_string());
        }
    }
    lines
}

#[test]
fn the_one_developer_guide_starts_at_the_release_and_says_what_to_expect() {
    // Scenario: El guion se sigue desde los assets
    let guide = read(&repo_root(), "docs/prueba-de-uno.md");
    assert!(
        !guide.contains("cargo build"),
        "a person follows it from the release assets, never from the compiler"
    );
    let steps: Vec<&str> = guide
        .split("\n## ")
        .skip(1)
        .filter(|step| step.starts_with(|c: char| c.is_ascii_digit()))
        .collect();
    assert!(steps.len() >= 10, "the guide walks the product end to end");
    let first = steps[0];
    for needed in ["releases/latest", "SHA256SUMS", "gh attestation verify"] {
        assert!(
            first.contains(needed),
            "the first step installs from the release and checks it: `{needed}`"
        );
    }
    for step in &steps {
        let title = step.lines().next().unwrap_or_default();
        for part in [
            "**Qué haces.**",
            "**Qué esperas ver.**",
            "**Dónde queda.**",
            "**Desviación conocida.**",
        ] {
            assert!(step.contains(part), "step `{title}` lacks {part}");
        }
    }
    // The report's template travels with the guide, and an unexercised row is
    // never written as passing.
    assert!(guide.contains("docs/qa/<fecha>-prueba-de-uno.md"));
    assert!(guide.contains("no se escribe como aprobada"));
    for doc in [
        "README.md",
        "LEEME.md",
        "docs/hito-v01.md",
        "docs/operations/release-pipeline.md",
    ] {
        assert!(
            read(&repo_root(), doc).contains("prueba-de-uno.md"),
            "{doc} does not link the guide"
        );
    }
}

#[test]
fn the_one_developer_guide_names_only_verbs_the_binary_has() {
    // Scenario: Los verbos del guion existen en el binario
    let bin = meltemi_bin();
    assert!(
        bin.exists(),
        "build the `meltemi` binary first (cargo test builds it)"
    );
    let help = Command::new(&bin).arg("help").output().expect("run help");
    assert!(help.status.success());
    let help = String::from_utf8_lossy(&help.stdout).into_owned();
    let subcommands = help
        .split("SUBCOMMANDS:")
        .nth(1)
        .and_then(|rest| rest.split("\n\n").next())
        .expect("help lists its subcommands");
    let known: std::collections::BTreeSet<&str> = subcommands
        .lines()
        .filter(|line| line.starts_with("    ") && !line.starts_with("     "))
        .filter_map(|line| line.split_whitespace().next())
        .collect();

    let guide = read(&repo_root(), "docs/prueba-de-uno.md");
    let mut named = std::collections::BTreeSet::new();
    for line in fenced_lines(&guide) {
        let Some(rest) = line.strip_prefix("meltemi ") else {
            continue;
        };
        let verb = rest
            .split_whitespace()
            .find(|word| !word.starts_with('-'))
            .expect("a verb after meltemi");
        assert!(
            known.contains(verb),
            "the guide runs `meltemi {verb}`, which the binary does not have:\n{line}"
        );
        named.insert(verb.to_string());
    }
    assert!(
        named.len() >= 15,
        "the guide covers the product, not one corner of it: {named:?}"
    );

    // Its local steps, against the binary: the version, and the diagnosis
    // pointed at an endpoint where nothing answers. The diagnosis must answer
    // with its report, say the daemon is not there, and start nothing.
    let out = Command::new(&bin)
        .arg("version")
        .output()
        .expect("run version");
    assert!(out.status.success(), "`meltemi version` exits 0");

    let scratch = std::env::temp_dir().join(format!("meltemi-docs-guide-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    let endpoint = if cfg!(windows) {
        format!(r"\\.\pipe\meltemi-docs-guide-{}", std::process::id())
    } else {
        scratch.join("nobody.sock").display().to_string()
    };
    let out = Command::new(&bin)
        .args(["doctor", "--json"])
        .env("MELTEMI_ENDPOINT", &endpoint)
        .env("MELTEMI_DATA_DIR", scratch.join("data"))
        .env("MELTEMI_CONFIG_DIR", scratch.join("config"))
        .output()
        .expect("run doctor");
    assert_eq!(
        out.status.code(),
        Some(14),
        "a daemon that does not answer is a failing row"
    );
    let report: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("doctor --json prints JSON");
    let rows = report["rows"].as_array().expect("rows");
    assert!(
        rows.iter()
            .any(|row| row["id"] == "daemon" && row["status"] == "fail"),
        "{report:#}"
    );
    assert_eq!(report["clean"], false);
    assert!(
        !scratch.join("nobody.sock").exists() && !scratch.join("data").exists(),
        "the diagnosis starts no daemon and writes nothing"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}
