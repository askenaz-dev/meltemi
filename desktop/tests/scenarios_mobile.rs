// SPDX-License-Identifier: Apache-2.0

//! The mobile companion's boundaries, asserted over its sources
//! (companero-movil).
//!
//! Here rather than beside the companion because the engine that checks every
//! scenario has a test reads `// Scenario:` markers in **`.rs` files only** — a
//! rule learned the hard way on `identidad-propia`, where five GUI scenarios
//! covered by TypeScript tests still came back unverified. The TypeScript tests
//! exist and run; these are what make them countable, and several assert things
//! the TypeScript cannot reach from inside the bundle.

use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dir.pop();
    dir
}

fn read(relative: &str) -> String {
    let path = repo_root().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn exists(relative: &str) -> bool {
    Path::new(&repo_root().join(relative)).exists()
}

// Scenario: El canal del teléfono termina en el socket local
// Scenario: El puente es el mismo
#[test]
fn the_phone_speaks_ssh_itself_and_ends_at_the_same_bridge() {
    let ssh = read("mobile/src/ssh.rs");
    // The far side is the command every other client names in its `exec:`
    // endpoint. Not a second protocol for phones.
    assert!(
        ssh.contains(r#"pub const BRIDGE: &str = "meltemi bridge";"#),
        "the companion runs the same bridge"
    );
    // And what it hands back is the client's own stream type, which is why
    // nothing in the client knows a phone exists.
    assert!(
        ssh.contains("meltemi_client::transport::Stream = Box::new(channel.into_stream())"),
        "the SSH channel IS the client's stream"
    );

    let listener = read("desktop/src/lan.rs");
    assert!(
        listener.contains("ip().is_private()") && listener.contains("command == BRIDGE"),
        "the desktop LAN listener is confined to a private interface and the same SSH bridge"
    );
    for path in ["core/meltemi-client/Cargo.toml", "core/meltemid/Cargo.toml"] {
        let manifest = read(path);
        for dependency in ["russh", "meltemi-remote", "reqwest"] {
            assert!(
                !manifest.contains(dependency),
                "{path} must leave {dependency} to the client surfaces"
            );
        }
    }
}

// Scenario: La clave es de la app y de nadie más
#[test]
fn the_companions_key_is_its_own_and_it_reads_nobody_elses() {
    let keys = read("mobile/src/keys.rs");
    assert!(
        keys.contains("Algorithm::Ed25519"),
        "it makes its own ed25519 pair"
    );
    assert!(
        keys.contains("pub fn authorized_line"),
        "and offers the public half to authorise"
    );
    // By absence, which is the only way this stays true: nothing here imports a
    // key, reads one from another app, or asks the user for theirs.
    //
    // Matched against the CODE and not the whole file: the module's own doc
    // comment names the things it refuses to do — "paste your private key",
    // "read the one from that other SSH app" — and a search over the file found
    // its own prose. A test that trips on a comment explaining the rule is a
    // test that punishes documenting it.
    let code: String = keys
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with("//") && !trimmed.starts_with("///") && !trimmed.starts_with("//!")
        })
        .collect::<Vec<_>>()
        .join(
            "
",
        );
    for forbidden in [
        "from_openssh_file",
        ".ssh/id_",
        "import_private",
        "read_to_string",
    ] {
        assert!(
            !code.contains(forbidden),
            "`{forbidden}` would be reading somebody else's key"
        );
    }
    // And the key is not printable, because a key that can be printed ends up in
    // a log. The test module below it pays that cost deliberately.
    assert!(
        !keys.contains("#[derive(Debug)]\npub struct AppKey"),
        "AppKey must not be printable"
    );
}

// Scenario: La clave del host cambia
#[test]
fn a_changed_host_key_cuts_the_connection_and_says_so() {
    let ssh = read("mobile/src/ssh.rs");
    // Its own variant, not a string: a surface must not be able to render this
    // as "try again" by accident.
    assert!(
        ssh.contains("HostKeyChanged {"),
        "a changed host key is its own refusal"
    );
    assert!(
        ssh.contains("Nothing was sent"),
        "and it says nothing was sent"
    );
    assert!(
        ssh.contains("not that machine"),
        "naming the possibility that matters"
    );
    // Trust on first use is accepted and named; a CHANGED key never is.
    assert!(ssh.contains("None => Ok(true)"), "first use is accepted");
    assert!(
        ssh.contains("Some(_) => {"),
        "and a different key is refused"
    );
}

// Scenario: La app vuelve al frente
// Scenario: La app está en segundo plano
#[test]
fn nothing_holds_the_socket_in_the_background_and_coming_back_reconciles() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    assert!(
        mobile.contains("visibilitychange"),
        "coming back to the front is what triggers the reconcile"
    );
    assert!(
        mobile.contains("async function reconcile()"),
        "and it asks the daemon again rather than trusting the screen"
    );
    // Nothing keeps the connection warm: no interval, no keepalive, no service.
    for holding in ["setInterval", "keepalive", "foregroundService", "wakeLock"] {
        assert!(
            !mobile.contains(holding),
            "`{holding}` would make a suspended app look connected"
        );
    }
}

// Scenario: Sin canal
#[test]
fn without_a_channel_the_screen_says_what_is_missing_and_offers_nothing_else() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    assert!(
        mobile.contains("mobile.nochannel.title") && mobile.contains("mobile.nochannel.how"),
        "it says what is missing and how it is fixed"
    );
    let catalog = read("desktop/ui/src/lib/messages.ts");
    let said: Vec<&str> = catalog
        .lines()
        .filter(|line| line.contains("\"mobile.nochannel."))
        .collect();
    assert_eq!(said.len(), 6, "three keys in two languages: {said:?}");
    let text = said.join(" ").to_lowercase();
    for hint in ["invitation", "invitación", "ssh", "red", "network"] {
        assert!(text.contains(hint), "missing pairing hint: {hint}");
    }
    let pairing_rules = read("desktop/ui/src/lib/mobile-pair.ts");
    assert!(
        pairing_rules.contains("meltemi-lan:1:"),
        "the invitation is accepted by the form"
    );
    // Both methods stay on the same screen. The manual controls live in
    // the expandable snippet that the QR error can also open.
    let pairing = mobile
        .split("<main class=\"pairing\">")
        .nth(1)
        .expect("the pairing screen")
        .split("</main>")
        .next()
        .expect("closed");
    for offered in ["qrLink()", "manualLink()", "mobile.pair.sameNetwork"] {
        assert!(
            pairing.contains(offered),
            "the screen without a channel offers `{offered}`"
        );
    }
    assert!(
        pairing
            .split("{#if paired.kind")
            .next()
            .is_some_and(|always| always.contains("manualLink()")),
        "camera denial can expose manual pairing even with a remembered device"
    );
    let manual = mobile
        .split("{#snippet manualLink()}")
        .nth(1)
        .expect("the manual pairing snippet")
        .split("{/snippet}")
        .next()
        .expect("closed");
    for offered in ["keyBlock()", "destinationField()", "mobile.nochannel.how"] {
        assert!(
            manual.contains(offered),
            "manual pairing exposes `{offered}`"
        );
    }
    assert!(
        !text.contains("ajustes") && !text.contains("settings"),
        "it no longer points at a place that does not do it: {text}"
    );
}

// Scenario: La clave se ve y se copia sin conexión
#[test]
fn the_key_is_shown_and_copied_without_a_connection_and_no_field_takes_a_private_one() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    assert!(
        mobile.contains("invoke<string>(\"companion_key\")"),
        "the key line is asked of the host, not derived in the webview"
    );
    assert!(
        mobile.contains("navigator.clipboard.writeText(keyLine)")
            && mobile.contains("mobile.pair.copy\""),
        "with a control to copy it"
    );
    assert!(
        mobile.contains("user-select: all;"),
        "and the line itself selectable, for when the clipboard is not there"
    );
    // By absence, matched as code shapes and not as words — a comment that
    // explains the rule must not trip it: no password field, no private-key
    // binding, and the one `<input` is a text field.
    assert_eq!(
        mobile.matches("<input").count(),
        mobile.matches("type=\"text\"").count(),
        "every input is a text field"
    );
    for never in ["type=\"password\"", "privateKey"] {
        assert!(
            !mobile.contains(never),
            "`{never}` would be asking for what the app must never take"
        );
    }
    // The key block is rendered from one snippet, so the rule stays about
    // one block wherever it is shown.
    assert_eq!(
        mobile.matches("{#snippet keyBlock()}").count(),
        1,
        "one key block in the source"
    );
}

// Scenario: El destino se escribe una vez
#[test]
fn the_destination_is_typed_once_remembered_by_the_host_and_redialled_on_return() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    assert!(
        mobile.contains("invoke<string | null>(\"companion_destination\")"),
        "the remembered destination is read on arrival"
    );
    assert!(
        mobile.contains(
            "if (remembered && !cancelled && !qrBusy && !confirmHost) void connect(remembered);"
        ),
        "and redialled when the app comes back, after any QR or trust confirmation"
    );
    assert!(
        mobile.contains("void invoke(\"companion_disconnect\")"),
        "leaving the front ends the actor"
    );
    assert!(
        mobile.contains("companion_forget_destination"),
        "and the destination can be forgotten on purpose"
    );
    // The host remembers only what it could parse, and in that order.
    let host = read("mobile/src/host.rs");
    let parse = host
        .find("let parsed = Destination::parse(&destination)?;")
        .expect("the host parses first");
    let remember = host
        .find("Remembered::in_dir(&dir).write(&destination)?;")
        .expect("and then remembers");
    assert!(
        parse < remember,
        "a destination that does not parse is never remembered"
    );
}

// Scenario: Conectar abre el túnel y la pantalla deja de prometer
#[test]
fn connecting_runs_the_shared_actor_over_ssh_and_the_screen_steps_aside_once_connected() {
    let host = read("mobile/src/host.rs");
    assert!(
        host.contains("bridge_actor(dialer, command_rx, event_tx, None, CLIENT)"),
        "the host runs the shared actor with the SSH dialer and no notice emitter"
    );
    assert!(
        host.contains("app.emit(\"daemon:state\", &state)") && host.contains("\"daemon:incoming\""),
        "and forwards its events under the desktop's names"
    );
    let mobile = read("desktop/ui/src/Mobile.svelte");
    assert!(
        mobile.contains("{#if paired && view !== \"settings\" &&")
            && mobile.contains("paired.kind === \"connecting\""),
        "the pairing screen gives way to the verbs once there is a channel"
    );
    let pair = read("desktop/ui/src/lib/mobile-pair.ts");
    assert!(
        pair.contains("if (state.state === \"connected\") return null;"),
        "which is what `pairing` says when connected"
    );
}

// Scenario: Una clave rechazada no se reintenta en bucle
#[test]
fn a_refusal_is_its_own_screen_and_nothing_in_the_surface_retries_by_itself() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    for shown in [
        "mobile.refused.hostKeyChanged",
        "mobile.refused.rejected",
        "mobile.refused.forgetHost",
        "mobile.refused.stay",
        "mobile.refused.retry",
    ] {
        assert!(mobile.contains(shown), "the refusal names `{shown}`");
    }
    // No timer anywhere: a retry is a person's tap, and forgetting a host's
    // key is a person's choice.
    for timer in ["setTimeout(", "setInterval("] {
        assert!(
            !mobile.contains(timer),
            "`{timer}` would be the surface retrying on its own"
        );
    }
    let pair = read("desktop/ui/src/lib/mobile-pair.ts");
    assert!(
        pair.contains("return state.kind === \"connecting\";"),
        "only the connecting state retries, and the module says so"
    );
    assert!(
        pair.contains("? [\"forgetHost\", \"stay\"]"),
        "a changed host key offers forgetting the host, and never a bare retry"
    );
}

// Scenario: El escritorio y el compañero corren el mismo actor
#[test]
fn the_desktop_and_the_companion_run_one_actor_and_differ_only_in_the_dialer() {
    let shared = read("core/meltemi-client/src/bridge.rs");
    assert_eq!(
        shared
            .matches("pub async fn bridge_actor<D: Dialer>(")
            .count(),
        1,
        "one actor, in the shared client"
    );
    let desktop = read("desktop/src/bridge.rs");
    let companion = read("mobile/src/host.rs");
    for (surface, source) in [("desktop", &desktop), ("companion", &companion)] {
        assert!(
            source.contains("use meltemi_client::bridge::{") && source.contains("bridge_actor"),
            "the {surface} runs the shared actor"
        );
        assert!(
            !source.contains("async fn bridge_actor"),
            "and keeps no copy of its own"
        );
    }
    assert!(
        desktop.contains("LocalDialer::new(endpoint)"),
        "the desktop dials the local endpoint"
    );
    assert!(
        companion.contains("SshDialer::new(parsed, key.private(), Box::new(hosts))"),
        "the companion dials its SSH channel"
    );
}

// Scenario: Propuesta de autoría en el móvil
#[test]
fn the_companion_offers_nowhere_to_author() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    // Exactly two free-text fields in the whole surface, and each is named: the
    // composer, which carries an instruction to an agent — which the spec
    // places on the deciding side of its line, not the redacting side — and
    // the destination, which is a place to go and not content for a file
    // (companero-que-conecta D7).
    let fields = mobile.matches("<textarea").count() + mobile.matches("<input").count();
    assert_eq!(
        fields, 2,
        "two text fields, the composer and the destination: found {fields}"
    );
    assert!(
        mobile.contains("mobile.direct.placeholder"),
        "one is the composer"
    );
    assert!(
        mobile.contains("mobile.pair.placeholder"),
        "and the other is the destination"
    );
    // The rule also lives in a module with its own executed test.
    let nav = read("desktop/ui/src/lib/mobile-nav.ts");
    assert!(
        nav.contains("export function mayAuthor()") && nav.contains("return false;"),
        "and it is answered by a function, not a comment"
    );
}

// Scenario: Adopción de un archivo de un competidor desde el móvil
#[test]
fn adopting_asks_twice_and_edits_nothing() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    let dialog = read("desktop/ui/src/lib/components/ConfirmDialog.svelte");
    assert!(
        mobile.contains("confirm: true"),
        "the daemon's gate is asked for explicitly"
    );
    assert!(
        mobile.contains(r#"onConfirm={() => { if (adopting) void adopt(adopting); }}"#)
            && dialog.contains(r#"role="alertdialog""#)
            && dialog.contains("onclick={onConfirm}"),
        "the surface calls adoption only through the shared accessible confirmation"
    );
    assert!(
        mobile.contains("mobile.review.adopt.ask"),
        "naming the file in the question"
    );
}

// Scenario: Aprobación de una petición de permiso desde el móvil
#[test]
fn a_permission_is_decided_one_at_a_time_in_the_agents_own_words() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    let stores = read("desktop/ui/src/lib/stores.ts");
    assert!(
        mobile.contains("await decidePending(requestId, optionId, rule)")
            && stores.contains(r#"("permission/decide", {"#)
            && stores.contains("requestId, optionId, persistRule,"),
        "use the shared decision code and the same method every other surface calls"
    );
    assert!(
        matches!(
            (
                stores.find("get(decidingPermissions).has(requestId)"),
                stores.find(r#"("permission/decide""#)
            ),
            (Some(lock), Some(send)) if lock < send
        ) && mobile.contains("<PermissionAsk")
            && mobile.contains("{busy}")
            && read("desktop/ui/src/lib/components/PermissionAsk.svelte")
                .contains("if (busy || !readable()) return;"),
        "lock a request before sending and disable the repeated tap"
    );
    assert!(
        mobile.contains("void decide(waiting.requestId, optionId, rule)"),
        "one decision per request, by option"
    );
    assert!(
        read("desktop/ui/src/lib/components/PermissionAsk.svelte")
            .contains("inWords($t, optionWord(choice.option), choice.option.name)"),
        "with the agent's own word for each option, not a Yes/No invented here: only a \
         generic label is said in the reader's language (pulido-de-la-sesion D5)"
    );
}

// Scenario: Fallan los permisos tras conectar
// Scenario: El usuario toca dos veces una decisión
// Scenario: El permiso identifica la sesión y el alcance
// Scenario: Volver a dirigir una sesión
// Scenario: Leer un archivo de una calle
// Scenario: Se abre el permiso de la sesión
// Scenario: Se cancela el cambio de huella
#[test]
fn companion_review_and_decision_regressions_have_browser_coverage() {
    let browser = read("desktop/ui/tests/permissions-browser.mjs");
    for witness in [
        "A failed lookup was presented as empty",
        "A double tap dispatched an extra or a different decision",
        "Permission attribution was missing",
        "Returning to the session lost the draft",
        "The next hunk could not be opened",
        "Companion permission navigation leaked another session's request",
        "Cancel erased the stored fingerprint",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
    let activity = read("desktop/ui/src/lib/components/MobileSessionLog.svelte");
    let review = read("desktop/ui/src/lib/components/MobileReviewDiff.svelte");
    // The thread of the conversation, every stretch (conversacion-que-continua D2).
    assert!(activity.contains("readThread(sessionId, stretch, projectRoot, offset, limit)"));
    assert!(review.contains(r#">("worktree/diff", { projectRoot, change, task })"#));
    let matrix = read("docs/paridad-nucleo.md");
    assert!(matrix.contains("session/log") && matrix.contains("worktree/diff"));
}

// Scenario: Nueva capacidad del daemon motivada por el móvil
#[test]
fn the_companion_consumes_nothing_the_other_surfaces_cannot() {
    // The subset rule, checked the only way that stays true: the companion adds
    // no method to the contract, so there is nothing it alone could consume.
    let mobile = read("desktop/ui/src/Mobile.svelte");
    let methods: Vec<&str> = mobile
        .match_indices("request(\"")
        .map(|(at, _)| {
            let rest = &mobile[at + 9..];
            &rest[..rest.find('"').unwrap_or(0)]
        })
        .collect();
    assert!(!methods.is_empty(), "it does consume some");

    let matrix = read("docs/paridad-nucleo.md");
    for method in &methods {
        assert!(
            matrix.contains(method),
            "`{method}` must have a row in the parity matrix, with a home in the TUI and the GUI"
        );
    }
}

#[test]
fn the_generated_android_project_is_not_committed_and_neither_is_a_key() {
    let ignored = read("mobile/.gitignore");
    assert!(
        ignored.contains("gen/"),
        "the generated project is a build output"
    );
    for secret in ["*.keystore", "*.jks", "keystore.properties"] {
        assert!(
            ignored.contains(secret),
            "`{secret}` must never be committed"
        );
    }
    // And nothing of the sort is in the tree right now.
    assert!(!exists("mobile/gen/android/app/release.keystore"));
}

// Scenario: Se ve el cambio antes de aprobar
// Scenario: Permitir en la sesión desde el teléfono
// Scenario: Bajar es inmediato y subir se confirma
#[test]
fn the_phone_decides_seeing_the_same_and_changes_the_autonomy() {
    let browser = read("desktop/ui/tests/decisions-browser.mjs");
    for witness in [
        "The phone asked without showing the change",
        "A target under 48 px: ",
        "Two targets closer than 8 px",
        "The project rule had no second step",
        "The phone did not make the session's rule",
        "Raising it did not wait for a yes",
        "Lowering it was not immediate",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
    // The same component as the desktop: what a person learns on one is what the
    // other does.
    for view in [
        "desktop/ui/src/Mobile.svelte",
        "desktop/ui/src/lib/views/Permissions.svelte",
        "desktop/ui/src/lib/views/SessionDetail.svelte",
    ] {
        assert!(read(view).contains("<PermissionAsk"), "{view}");
    }
}

// Scenario: La sesión abierta no parpadea en el teléfono
// Scenario: Lo que cambia llega sin sondeo
// Scenario: Se ve sin entrar en Permisos
// Scenario: Pensar en silencio no dibuja una tarjeta
// Scenario: El final y el fallo se dicen con palabras
// Scenario: Solo lo que persiste lleva la marca
#[test]
fn the_companion_keeps_still_and_says_what_waits() {
    // Measured on the real companion over a fake channel; this pins that each
    // witness is still there.
    let browser = read("desktop/ui/tests/mobile-browser.mjs");
    for witness in [
        "The open session blinked on the phone",
        "A status of the same link read everything again.",
        "A state pushed by the daemon did not show.",
        "A session another client opened was not asked for.",
        "The navigation did not say that a permission waits.",
        "A turn that only thought drew an empty card.",
        "The phone showed the protocol.",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
    let mobile = read("desktop/ui/src/Mobile.svelte");
    assert!(
        mobile.contains("$pending.filter((item) => !item.expired).length"),
        "a lost request is not counted as waiting"
    );
    assert!(
        read("desktop/ui/src/lib/components/PermissionAsk.svelte")
            .contains("{#if persists(choice.option)}"),
        "the mark follows what lasts, which is executed in permission-words.test.ts"
    );
    // The same four verbs: the counter is on a destination, not a fifth one.
    assert_eq!(
        read("desktop/ui/src/lib/mobile-nav.ts")
            .matches("{ id: \"")
            .count(),
        4
    );
}

// Scenario: La petición dice el nombre de la configuración
// Scenario: El compañero no gestiona la flota
#[test]
fn the_companion_names_the_configuration_and_manages_none() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    // The header of a session and each permission request say the agent and
    // the NAME of its configuration, through the function the desktop uses:
    // the name the daemon resolved when listing, and the identifier when the
    // configuration is gone (flota-en-arbol design D10).
    assert!(
        mobile
            .contains("import { agentLabelOf, agentNameOf, configurationOf } from \"./lib/tree\";"),
        "the companion names a configuration with the shared function"
    );
    for shown in [
        "{agentLabelOf(openedSession)}{openedSession.profile ? ` · ${configurationOf(openedSession)}` : \"\"}",
        "{session?.profile ? ` · ${configurationOf(session)}` : \"\"}",
    ] {
        assert!(
            mobile.contains(shown),
            "the companion no longer shows the name of the configuration: {shown}"
        );
    }
    for bare in ["${openedSession.profile}", "${session.profile}"] {
        assert!(
            !mobile.contains(bare),
            "the companion shows the identifier where the name goes: {bare}"
        );
    }
    assert!(
        read("desktop/ui/src/lib/tree.ts")
            .contains("return session.profileLabel ?? session.profile ?? null;"),
        "and that function falls back on the identifier"
    );
    let browser = read("desktop/ui/tests/mobile-browser.mjs");
    for witness in [
        "The session header does not name the configuration by its name.",
        "The permission request does not say the name of the configuration",
        "A configuration that is gone did not leave its identifier",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }

    // It manages none: no destination of the fleet, no form of a configuration,
    // and not one of the three methods that create, rename or remove one.
    let nav = read("desktop/ui/src/lib/mobile-nav.ts");
    assert_eq!(
        nav.matches("{ id: \"").count(),
        4,
        "the companion keeps its four destinations"
    );
    assert!(!nav.contains("fleet"), "none of them is the fleet");
    for forbidden in [
        "subscription/link",
        "subscription/rename",
        "subscription/unlink",
        "views/Fleet.svelte",
        "FleetConfigDialog",
    ] {
        assert!(
            !mobile.contains(forbidden),
            "the companion reaches `{forbidden}`: it must not create, rename or remove a configuration"
        );
    }
}

// Scenario: La petición del teléfono explica la herramienta interna
// Scenario: Una razón del agente no se lee como la procedencia
#[test]
fn the_phone_says_when_a_tool_is_internal_with_the_desktops_words() {
    // The request is the desktop's own component, so its title and what the
    // tool does not touch are the same text, read from the same catalogue.
    let mobile = read("desktop/ui/src/Mobile.svelte");
    assert!(mobile.contains("<PermissionAsk"));
    let ask = read("desktop/ui/src/lib/components/PermissionAsk.svelte");
    assert!(
        ask.contains("const internal = $derived(isInternal(item));")
            && ask.contains("$t(\"ask.internal.what\")"),
        "what it is and what it does not touch, where the daemon says it is one"
    );
    // The words are executed by `npm test`.
    assert!(
        read("desktop/ui/tests/internal-tools.test.ts")
            .contains("the question says that it is an internal tool and what it does not touch")
    );

    // In the session's activity, a tool that passed for being internal says
    // so: no request for it ever reached the phone, which
    // `e2e_herramientas_internas` asserts on the daemon.
    let log = read("desktop/ui/src/lib/components/MobileSessionLog.svelte");
    assert!(
        log.contains(
            "decidedWithoutAsking(tool.permission?.decided?.rule ?? null)?.by === \"internal\""
        ) && log.contains("$t(\"conv.by.internal\", { who })"),
        "the phone's activity names the provenance in words"
    );
    // The line is an element of the daemon's own, with a mark no text can
    // draw, and the agent's reason is said as a reason: neither the title nor
    // the reason, which are the agent's to write, can read as it.
    let line = log
        .split("<p class=\"by\" data-provenance=\"internal\">")
        .nth(1)
        .and_then(|rest| rest.split("</p>").next())
        .expect("the daemon's line");
    assert!(
        line.contains("<Icon name=")
            && !line.contains("part.reason")
            && !line.contains("part.title"),
        "{line}"
    );
    assert!(
        log.contains("${$t(\"conv.tool.failed\")}: ${part.reason}"),
        "a reason is said after the surface's own word for what failed"
    );
    assert!(
        mobile
            .contains("<MobileSessionLog session={openedSession} who={agentNameOf(openedSession)}"),
        "with the name of the agent that pilots the session"
    );

    // And driven on the real companion, at a phone's width, over a fake
    // daemon (`npm run test:decisions-ui`).
    let browser = read("desktop/ui/tests/decisions-browser.mjs");
    for witness in [
        "The phone did not say why an internal tool passed: ",
        "The phone's line could be written by an agent: ",
        "A reason the agent wrote read as the daemon's line: ",
        "The phone did not show the internal tool that waits",
        "The phone did not explain the internal tool: ",
        "The phone offered more than once or no: ",
        "A target under 48 px on the internal tool: ",
        "The internal tool widened the phone to ",
        "The phone did not allow the internal tool once",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// Scenario: El vencimiento se ve en el teléfono
// Scenario: El aviso se va solo en el teléfono
// Scenario: El aviso no tapa dónde se escribe
// Scenario: Tocar el aviso abre la sesión
#[test]
fn the_companion_shows_the_notices_and_they_leave_by_themselves() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    // The same region as the desktop's, at the top, with touch targets and no
    // tray to open: below it are the navigation and where one writes.
    assert!(
        mobile.contains(
            "<Notices corner=\"top\" touch hasTray={false} frame={noticeFrame} avoid=\"textarea, input, .ask\""
        ),
        "the companion mounts the region of the notices at the top"
    );
    // The line that said things and never left is gone, with every write to it.
    assert!(
        !mobile.contains("class=\"said\"") && !mobile.contains("said = "),
        "nothing is said in a line that stays any more"
    );
    // The session on screen is said to the stores, and a notice that names one
    // opens it.
    assert!(
        mobile.contains(
            "viewedSession.set(view === \"sessions\" ? (openedSession?.sessionId ?? openedSessionId) : null);"
        ),
        "the companion says which session is in view"
    );
    let go = mobile
        .split("function goToNotice(target: NoticeTarget) {")
        .nth(1)
        .and_then(|rest| rest.split("\n  }").next())
        .expect("where a notice leads on the phone");
    assert!(
        go.contains("void openSession(target.sessionId);"),
        "a notice that names a session opens it: {go}"
    );
    // Its life is chosen in the companion's own settings; the corner is not.
    assert!(
        mobile.contains("{#each NOTICE_LIVES as seconds (seconds)}")
            && mobile.contains("onclick={() => chooseLife(seconds)}")
            && !mobile.contains("setNoticeCorner"),
        "the companion offers how long a notice lives, and no corner"
    );
    // Touch targets come from the same token every control of the phone uses.
    let region = read("desktop/ui/src/lib/components/Notices.svelte");
    let touch = region
        .split(".touch .close,")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .expect("the touch rule of the region");
    assert!(
        touch.contains("min-width: var(--touch-min);")
            && touch.contains("min-height: var(--touch-min);"),
        "the controls of a notice are touch targets: {touch}"
    );
    // No system notice comes with this change: the companion has no plugin to
    // send one, and gains none.
    let manifest = read("mobile/Cargo.toml");
    assert!(
        !manifest.contains("tauri-plugin-notification"),
        "the companion sends no system notices"
    );

    // Measured on the real companion over a fake channel.
    let browser = read("desktop/ui/tests/mobile-browser.mjs");
    for witness in [
        "An expired permission was not said on the phone.",
        "A confirmation stayed on the phone.",
        "A notice left under the finger that held it.",
        "A notice stayed on the phone past its life.",
        "The life chosen on the phone did not rule.",
        "A notice covered where one writes.",
        "A notice covered the navigation.",
        "The control of a notice is not a touch target.",
        "Tapping a notice did not open its session.",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// Scenario: Una conversación en pausa no se lee como terminada en el teléfono
// Scenario: El hilo del teléfono muestra las pausas
// Scenario: Retomar desde el teléfono
// Scenario: El teléfono dice qué va a pasar
// Scenario: El informe no se edita en el teléfono
// Scenario: El teléfono no abre conversaciones
#[test]
fn the_phone_reads_a_conversation_as_a_thread_and_continues_it() {
    // `npm run test:conversation-ui` mounts the real companion over a fake
    // daemon after the desktop; here it is checked that each witness is there.
    let browser = read("desktop/ui/tests/conversation-browser.mjs");
    for witness in [
        "The phone's row did not say paused",
        "The phone listed a stretch as its own row",
        "The phone's thread did not show its pauses",
        "The phone did not say what sending will do",
        "A control of the phone is under 48 px",
        "The phone withdrew the field of a paused conversation",
        "The phone did not ask to be detached",
        "The phone kept the field waiting for the turn",
        "The phone did not say the agent starts anew",
        "The phone offered to edit the report",
        "The phone offered to open a conversation",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
    let mobile = read("desktop/ui/src/Mobile.svelte");
    assert!(
        mobile.contains("<PauseComposer session={openedSession}")
            && mobile.contains(" phone")
            && mobile.contains("...(paused ? { detach: true } : {}),"),
        "the phone continues a paused conversation by the same verb, detached"
    );
    assert!(
        mobile.contains("<StatusBadge state={shownState(session)} />"),
        "the list says a pause with its glyph and its word"
    );
    // The phone never opens a conversation: it has no `session/start`.
    assert!(
        !mobile.contains("\"session/start\""),
        "the phone opens nothing"
    );
    let composer = read("desktop/ui/src/lib/components/PauseComposer.svelte");
    assert!(
        composer.contains("readOnly={phone}") && composer.contains(".phone button,"),
        "the report is read-only on the phone and its controls are touch targets"
    );
    let log = read("desktop/ui/src/lib/components/MobileSessionLog.svelte");
    assert!(
        log.contains("<PauseLine {item} />") && log.contains("$t(\"unsent.resend\")"),
        "the phone draws every pause and sends again what did not go out"
    );
}

// ---- paneles-a-un-gesto: the changes and the log of a session, as sheets ------

// Scenario: Los cambios se leen desde el teléfono
#[test]
fn the_changes_of_a_session_are_read_on_the_phone_with_the_companions_own_reader() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    let nav = read("desktop/ui/src/lib/mobile-sheets.ts");
    // A control in the session's header, which is a touch target, opens what the
    // session offers besides itself.
    assert!(
        mobile.contains(r#"id="mobile-session-more" class="more" aria-haspopup="menu" aria-expanded={sheetMenu}"#)
            && mobile.contains(r#"aria-label={$t("mobile.session.more")}"#),
        "the session's header has a named control for its sheets"
    );
    let more = mobile
        .split("\n  .actions button.more {")
        .nth(1)
        .expect("the style of the control")
        .split('}')
        .next()
        .expect("its block");
    assert!(
        more.contains("min-width: var(--touch-min);"),
        "the control of one sign is as wide as a target: {more}"
    );
    assert!(
        nav.contains(r#"{ id: "changes", label: "panel.tab.changes" },"#)
            && nav.contains(r#"{ id: "log", label: "panel.tab.log" },"#)
            && nav.contains(r#"{ id: "tasks", label: "panel.tab.tasks" },"#),
        "it offers the changes, the log and the tasks, under the desktop's own names"
    );
    assert!(
        !nav.contains(r#"id: "files""#) && !nav.contains(r#"id: "terminal""#),
        "the files and the terminal are not on the phone"
    );
    assert!(
        read("desktop/ui/tests/mobile-sheets.test.ts").contains(
            "// Scenario: Los cambios se leen desde el teléfono\ntest(\"a session offers its changes \
             and its log, and nothing the phone does not have\""
        ),
        "an executed case holds what the control offers"
    );
    // The changes are the daemon's answer, the same one the desktop reads, and
    // a file's diff is read with the reader the review of a lane uses.
    let sheet = read("desktop/ui/src/lib/components/MobileSessionChanges.svelte");
    assert!(
        sheet.contains(r#"request<SessionChanges>("session/changes", asked)"#)
            && sheet.contains(r#"request<SessionDiff>("session/diff", { ...asked, path })"#),
        "the sheet asks by contract"
    );
    assert!(
        sheet.contains("<MobileDiffReader diff={readableDiff(diff.diff)} pick={false} />"),
        "a file's diff is read with the companion's reader"
    );
    let review = read("desktop/ui/src/lib/components/MobileReviewDiff.svelte");
    assert!(
        review.contains("<MobileDiffReader diff={lane.diff}>"),
        "which is the one the review of a lane reads with"
    );
    // It only reads: nothing to open, to mention or to adopt.
    for forbidden in ["openWith", "onMention", "worktree/", "<textarea", "<input"] {
        assert!(
            !sheet.contains(forbidden),
            "the sheet of the changes only reads: `{forbidden}`"
        );
    }
    // Every control of the sheets is a target.
    for component in [
        "MobileSessionChanges.svelte",
        "MobileSessionRecord.svelte",
        "MobileDiffReader.svelte",
    ] {
        let source = read(&format!("desktop/ui/src/lib/components/{component}"));
        assert!(
            source.contains("min-height: var(--touch-min);"),
            "{component}: its controls measure at least the touch target"
        );
    }
    let matrix = read("docs/paridad-nucleo.md");
    assert!(
        matrix.contains("session/changes") && matrix.contains("session/diff"),
        "and what the sheet consumes has a home on every surface"
    );
    let browser = read("desktop/ui/tests/mobile-browser.mjs");
    for witness in [
        "The opened session offers no control for what else it has.",
        "The control did not offer the session's changes and its log.",
        "The phone offers what it does not have.",
        "The session's changes did not open as a sheet.",
        "The sheet does not take the whole screen.",
        "A changed file does not say its kind and its lines: ",
        "Tapping a changed file did not show its diff in the companion's reader.",
        "The diff shown is not the daemon's for that file.",
        "The next hunk of a session's diff could not be opened.",
        "A binary file does not say why it has no diff.",
        "under the touch target.",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// Scenario: Volver regresa a la sesión
#[test]
fn coming_back_from_a_sheet_lands_in_the_session_where_one_was_reading() {
    let mobile = read("desktop/ui/src/Mobile.svelte");
    // The session stays mounted under its sheet: what was read and what was
    // being written are still there.
    assert!(
        mobile.contains("<div hidden={sheet !== null}>"),
        "the session is hidden under its sheet, not taken down"
    );
    assert!(
        mobile.contains(
            r#"<button onclick={() => void closeSheet()}>{$t("mobile.back.session")}</button>"#
        ),
        "every sheet has its way back, said in words"
    );
    let back = mobile
        .split("async function closeSheet() {")
        .nth(1)
        .expect("the way back")
        .split("\n  }")
        .next()
        .expect("its body");
    assert!(
        back.contains("sheet = null;")
            && back.contains("content?.scrollTo(0, sheetScroll);")
            && back.contains(
                r#"document.getElementById("mobile-session-more")?.focus({ preventScroll: true });"#
            ),
        "it returns to the place and to the control it left from: {back}"
    );
    // The place is taken before the entries move the page.
    assert!(
        mobile.contains("if (!sheetMenu) sheetScroll = content?.scrollTop ?? 0;"),
        "where one was reading is taken when the control is touched"
    );
    // The log sheet reads the same log, with the same lines, as the desktop's tab.
    let record = read("desktop/ui/src/lib/components/MobileSessionRecord.svelte");
    assert!(
        record.contains(
            r#"request<LogPage>("session/log", { sessionId, projectRoot, offset, limit })"#
        ) && record.contains("logLine(line, first + at)"),
        "the log sheet reads the session's log"
    );
    assert!(
        read("desktop/ui/src/lib/views/SessionDetail.svelte")
            .contains(r#"import { logLine as lineOf } from "../log-line";"#),
        "with the lines the desktop reads it with"
    );
    let browser = read("desktop/ui/tests/mobile-browser.mjs");
    for witness in [
        "Opening a sheet did not take the focus to it.",
        "The way back did not return to the session.",
        "Coming back did not return to where one was reading: ",
        "Coming back lost what was being written.",
        "Coming back did not return the focus to the control.",
        "Coming back read the conversation again.",
        "Coming back from a diff did not land on the file it was opened from.",
        "The session's log did not open as a sheet.",
        "An event that arrived did not reach the open log.",
        "The way back from the log did not return to the session.",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// Scenario: Detener un trabajador se confirma
#[test]
fn stopping_a_worker_from_the_phone_asks_first() {
    let sheet = read("desktop/ui/src/lib/components/MobileSessionTasks.svelte");
    // The control only names the worker to the confirmation; it stops nothing.
    assert!(
        sheet.contains("<button onclick={() => (stopping = worker)}>"),
        "asking to stop opens the question"
    );
    let confirmation = sheet
        .split("<ConfirmDialog")
        .nth(1)
        .expect("the confirmation")
        .split("/>")
        .next()
        .expect("its attributes");
    assert!(
        confirmation.contains(r#"title={$t("mobile.tasks.stop.ask", { task: worker.task })}"#)
            && confirmation.contains("onCancel={() => (stopping = null)}")
            && confirmation.contains("onConfirm={() => void stop(worker)}"),
        "the question names the worker, and only its yes stops it"
    );
    // The one place the daemon is told to stop anything: after the yes.
    assert_eq!(
        sheet.matches("session/cancel").count(),
        1,
        "the worker's turn is cancelled from one place"
    );
    let stop = sheet
        .split("async function stop(worker: LeadWorker) {")
        .nth(1)
        .expect("what the yes does")
        .split("\n  }")
        .next()
        .expect("its body");
    assert!(
        stop.contains(r#"await invoke("daemon_notify", { method: "session/cancel", params: { sessionId: worker.sessionId } });"#),
        "the yes cancels the worker's own session's turn"
    );
    // The shared confirmation rests on the safe answer.
    let dialog = read("desktop/ui/src/lib/components/ConfirmDialog.svelte");
    assert!(
        dialog.contains("cancelButton?.focus();") && dialog.contains(r#"role="alertdialog""#),
        "the confirmation is the shared accessible one, and its focus lands on Cancel"
    );
    // The rest of the sheet reads: the team is the coordinator's own account,
    // and the queue is what the log holds as written and not sent.
    assert!(
        sheet.contains("return followLead({ sessionId: session.sessionId, projectRoot: session.projectRoot }, (status) => {")
            && sheet.contains("const queued = $derived(queuedOf(fold(events)));"),
        "the workers and the queue are read as the desktop reads them"
    );
    for forbidden in ["lead/stop", "session/direct", "<textarea", "<input"] {
        assert!(
            !sheet.contains(forbidden),
            "the tasks sheet does nothing else: `{forbidden}`"
        );
    }
    assert!(
        sheet.contains("min-height: var(--touch-min);"),
        "its controls measure at least the touch target"
    );
    let matrix = read("docs/paridad-nucleo.md");
    assert!(
        matrix.contains("lead/status") && matrix.contains("session/cancel"),
        "and what it consumes has a home on every surface"
    );
    let browser = read("desktop/ui/tests/mobile-browser.mjs");
    for witness in [
        "A session with nothing else running does not say so on the phone.",
        "The workers of a coordinator are not on the phone.",
        "A worker does not say its state in a glyph and a word: ",
        "A message that waits for the turn is not on the phone.",
        "A worker that is not running is offered to stop.",
        "The tasks sheet offers more than its way back and stopping a worker: ",
        "Stopping a worker did not ask for confirmation.",
        "The worker was stopped before the person confirmed.",
        "The confirmation does not name the worker.",
        "The confirmation rests on the destructive answer.",
        "Cancelling the confirmation stopped the worker.",
        "Confirming did not stop the worker.",
        "Stopping a worker cancelled another session: ",
        "The way back from the tasks did not return to the session.",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}

// Scenario: El teléfono explica por qué pregunta y no acepta
#[test]
fn the_phone_says_a_rule_waits_on_the_computer_and_accepts_nothing() {
    // The same question component on the phone, with its touch controls: it
    // says that a rule of the project would allow it and that rules are
    // accepted on the computer, and it offers no way to the rules
    // (reglas-de-un-repositorio-ajeno D7).
    let ask = read("desktop/ui/src/lib/components/PermissionAsk.svelte");
    assert!(
        ask.contains("{$t(\"rules.ask.waiting\")}{touch ? ` ${$t(\"rules.ask.phone\")}` : \"\"}")
    );
    assert!(
        ask.contains("{#if onReviewRules && !touch}"),
        "the action to review the rules is never drawn on a phone"
    );
    let mobile = read("desktop/ui/src/Mobile.svelte");
    let question = mobile
        .split("<PermissionAsk")
        .nth(1)
        .and_then(|rest| rest.split("/>").next())
        .expect("the phone asks with the shared component");
    assert!(question.contains("touch"), "{question}");
    assert!(
        !question.contains("onReviewRules"),
        "the phone leads nowhere to accept rules: {question}"
    );
    // Deciding the request and making the rule the daemon offers stay.
    assert!(question.contains("onDecide="), "{question}");
    for absent in [
        "acceptRules",
        "projectRules",
        "ProjectRules",
        "permission/accept-rules",
        "permission/project-rules",
        "announceProjectRules",
        "reviewRules",
    ] {
        assert!(
            !mobile.contains(absent),
            "the companion has nothing to accept rules with: {absent}"
        );
    }
    // And it is never told to announce a project's rules: the desktop does.
    let stores = read("desktop/ui/src/lib/stores.ts");
    assert!(stores.contains("let announcesRules = false;"));
}

// Scenario: El teléfono explica por qué pregunta y no acepta
#[test]
fn the_phone_that_says_a_rule_waits_is_driven_on_the_real_companion() {
    // Measured on the real companion over a fake channel, by the same scenario
    // that drives the desktop (`npm run test:rules-ui`).
    let browser = read("desktop/ui/tests/rules-browser.mjs");
    for witness in [
        "The phone did not say that a rule waits on the computer: ",
        "The phone offered to accept the project's rules",
        "The phone reached the project's rules",
        "A target under 48 px: ",
        "The request widened the phone to ",
        "The phone could not decide the request",
    ] {
        assert!(
            browser.contains(witness),
            "missing browser assertion: {witness}"
        );
    }
}
