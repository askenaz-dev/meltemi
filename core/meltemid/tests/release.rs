// SPDX-License-Identifier: Apache-2.0

//! Release-distribution lint (distribucion-releases): the versioning policy,
//! the release pipeline with its hard gates, the signing/verification docs, the
//! auditable installers, and the crate-namespace metadata must all be present
//! and coherent. A docs/pipeline lint over the repository's own files.

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dir.pop(); // core
    dir.pop(); // <root>
    dir
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|_| panic!("missing file: {rel}"))
}

#[test]
fn versioning_policy_defines_breaking_changes_and_single_version() {
    // Scenario: Ruptura exige minor
    // the policy defines what breaks and bumps.
    let root = repo_root();
    let policy = read(&root, "docs/versionado.md");
    assert!(policy.contains("SemVer"), "policy names SemVer");
    assert!(policy.contains("minor"), "breaking → minor pre-1.0");
    for contract in ["proto/", "CLI grammar", "artifact format"] {
        assert!(
            policy.contains(contract),
            "the breaking-change definition covers `{contract}`"
        );
    }
    // Single workspace version (source of truth in the root manifest). The
    // literal `0.1.0` used to be asserted here, which made every bump of the
    // number turn red the test that exists to keep the number singular — and it
    // did, at 0.1.1. What the policy actually requires is that the root manifest
    // declares one version and every member inherits it, so that is what is
    // checked.
    let manifest = read(&root, "Cargo.toml");
    let (_, workspace_package) = manifest
        .split_once("[workspace.package]")
        .expect("the root manifest declares [workspace.package]");
    let version = workspace_package
        .lines()
        .take_while(|line| !line.trim_start().starts_with('[')) // that section only
        .find_map(|line| line.trim().strip_prefix("version = "))
        .expect("[workspace.package] carries the version")
        .trim()
        .trim_matches('"');
    assert!(
        version.split('.').count() == 3 && version.split('.').all(|p| p.parse::<u32>().is_ok()),
        "the workspace version is a semver triple, found {version:?}"
    );
    for member in [
        "core/meltemid/Cargo.toml",
        "tui/Cargo.toml",
        "desktop/Cargo.toml",
        "proto/meltemi-proto/Cargo.toml",
    ] {
        assert!(
            read(&root, member).contains("version.workspace = true"),
            "{member} inherits the single workspace version instead of carrying its own"
        );
    }
}

/// The value of an `env:` declaration in a workflow, by key. Only the
/// declaration matches: a shell line that merely expands `${KEY}` does not
/// begin with `KEY:`.
fn workflow_env(text: &str, key: &str) -> String {
    text.lines()
        .find(|line| line.trim_start().starts_with(&format!("{key}:")))
        .and_then(|line| line.split_once(':'))
        .map(|(_, value)| value.trim().trim_matches('"').to_string())
        .unwrap_or_else(|| panic!("no `{key}` is declared"))
}

#[test]
fn a_push_to_main_packages_every_platform_and_leaves_it_downloadable() {
    // Scenario: Push a main deja el build descargable
    // the integration path builds the release path's per-platform artifacts and
    // uploads them as artifacts of the run.
    let wf = read(&repo_root(), ".github/workflows/build.yml");

    // Triggered by main, and by hand — the second is also the first cadence
    // dial: dropping the push trigger leaves a working manual path (design D5).
    assert!(
        wf.contains("branches: [\"main\"]"),
        "the integration build runs on a push to main"
    );
    assert!(
        wf.contains("workflow_dispatch:"),
        "and can be run by hand, which is the cadence dial"
    );
    for os in ["ubuntu-latest", "macos-latest", "windows-latest"] {
        assert!(wf.contains(os), "the integration build runs on {os}");
    }

    // The same six files the release path produces: three core archives and
    // three normalized installers, all built here.
    for artifact in [
        "meltemi-Windows.zip",
        "meltemi-macOS.tar.gz",
        "meltemi-Linux.tar.gz",
        "meltemi-desktop-Windows.msi",
        "meltemi-desktop-macOS.dmg",
        "meltemi-desktop-Linux.deb",
    ] {
        assert!(
            wf.contains(artifact),
            "the integration build produces {artifact}"
        );
    }
    assert!(
        wf.contains("tauri build"),
        "the desktop installers are bundled, not assumed"
    );
    assert!(
        wf.contains("SHA256SUMS"),
        "the run's own manifest of what it built travels with it"
    );

    // And it ends downloadable from the run page.
    assert!(
        wf.contains("actions/upload-artifact"),
        "the output is uploaded as an artifact of the run"
    );
}

#[test]
fn the_integration_artifact_names_its_commit_and_bounds_its_retention() {
    // Scenario: Nombre del artefacto declara commit y build
    // Scenario: Retención acotada y declarada
    // the name says unsigned build and which commit; the retention is a number
    // in the pipeline, not an open-ended default.
    let wf = read(&repo_root(), ".github/workflows/build.yml");

    let name = wf
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("name: meltemi-"))
        .expect("the uploaded artifact is named");
    assert!(
        name.contains("unsigned"),
        "the artifact name declares it is an unsigned build: {name}"
    );
    assert!(
        name.contains("short_sha"),
        "and identifies the commit that produced it: {name}"
    );
    assert!(
        wf.contains("GITHUB_SHA:0:8"),
        "the short SHA is derived from the commit being built"
    );

    // The files INSIDE keep the stable, version-free names of the release path,
    // so this rehearses the normalization step too (design D3). A per-run name
    // there would stop rehearsing exactly the step that breaks unnoticed.
    assert!(
        wf.contains("normalized $(basename \"$src\") -> $dest"),
        "the installers are renamed to the stable scheme, as a release does"
    );

    let retention = wf
        .lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("retention-days:"))
        .expect("the pipeline declares how long these artifacts live")
        .trim()
        .parse::<u32>()
        .expect("the retention is a number of days");
    assert!(
        retention > 0 && retention <= 90,
        "the retention is bounded, not indefinite: found {retention} days"
    );
}

#[test]
fn the_size_budgets_are_the_same_numbers_in_every_packaging_path() {
    // Scenario: Presupuesto excedido falla el build de integración
    // both packaging paths measure against the same limits and exit non-zero.
    // This is the test that answers the one real cost of keeping the integration
    // build in a file of its own (design D1): two files that must agree
    // eventually do not, unless something fails when they stop agreeing.
    let root = repo_root();
    let release = read(&root, ".github/workflows/release.yml");
    let build = read(&root, ".github/workflows/build.yml");

    for budget in [
        "MELTEMI_TUI_BUDGET_BYTES",
        "MELTEMI_GUI_INSTALLER_BUDGET_BYTES",
        "MELTEMI_ADAPTER_BUDGET_BYTES",
    ] {
        let on_release = workflow_env(&release, budget);
        let on_build = workflow_env(&build, budget);
        assert_eq!(
            on_release, on_build,
            "`{budget}` is {on_release} in .github/workflows/release.yml and \
             {on_build} in .github/workflows/build.yml; a budget measured \
             differently depending on which file runs it is not a budget"
        );
        assert!(
            build.contains(&format!("${{{budget}}}")),
            "the integration build measures against `{budget}`, not just declares it"
        );
    }
    // Measuring without failing is a report, not a gate.
    assert!(
        build.matches("exit 1").count() >= 3,
        "each budget aborts the integration build when exceeded"
    );
}

/// A workflow with its comment lines removed. The negative assertions below are
/// about what the pipeline *does*, and both workflows explain in prose the very
/// things they must never execute — a naive substring search would trip on the
/// explanation instead of on the deed.
fn executable_lines(workflow: &str) -> String {
    workflow
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One job of a workflow: from its `  <name>:` header to the next job header at
/// the same indentation.
fn job_block(workflow: &str, job: &str) -> String {
    let header = format!("  {job}:");
    let mut inside = false;
    let mut block: Vec<&str> = Vec::new();
    for line in workflow.lines() {
        let is_job_header = line.starts_with("  ")
            && !line.starts_with("   ")
            && !line.trim_start().starts_with('#')
            && line.trim_end().ends_with(':');
        if inside && is_job_header {
            break;
        }
        if line.trim_end() == header {
            inside = true;
        }
        if inside {
            block.push(line);
        }
    }
    assert!(inside, "the workflow declares a `{job}` job");
    block.join("\n")
}

#[test]
fn the_integration_build_cannot_create_or_sign_a_release() {
    // Scenario: El build de integración no crea release
    // Scenario: La ruta de integración no puede publicar
    // nothing on this path creates, signs or attests anything — and the token it
    // runs with could not, even if a step tried.
    let wf = executable_lines(&read(&repo_root(), ".github/workflows/build.yml"));

    // The deeds, absent.
    for forbidden in [
        "gh release",
        "release create",
        "softprops/action-gh-release",
        "upload-release-asset",
        "actions/attest",
        "minisign",
        ".minisig",
    ] {
        assert!(
            !wf.contains(forbidden),
            "the integration build must not contain `{forbidden}`: this path \
             packages, it does not publish, sign or attest"
        );
    }

    // And the permission that would be needed, absent too — which is what makes
    // the guarantee structural instead of a promise (design D6). Every write
    // scope at once: contents, id-token, attestations.
    assert!(
        !wf.contains(": write"),
        "the integration build grants no write permission of any kind"
    );
    let permissions: Vec<&str> = wf
        .lines()
        .skip_while(|line| line.trim_end() != "permissions:")
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .map(str::trim)
        .collect();
    assert_eq!(
        permissions,
        ["contents: read"],
        "the integration build declares read-only permissions and nothing else"
    );
}

#[test]
fn the_release_path_opens_only_where_the_gate_says_so() {
    // Scenario: CI de una PR no publica; Recuperación valida el CI
    let root = repo_root();
    let wf = read(&root, ".github/workflows/release.yml");
    let authorize = job_block(&wf, "authorize");
    assert!(wf.contains("workflow_run:") && wf.contains("workflows: [CI]"));
    assert!(wf.contains("ci_run_id:") && wf.contains("queue: max"));
    for guard in [
        "github.ref == 'refs/heads/main'",
        "conclusion == 'success'",
        "event == 'push'",
        "head_branch == 'main'",
        "head_repository.full_name == github.repository",
    ] {
        assert!(authorize.contains(guard), "authority guard: {guard}");
    }
    assert!(authorize.contains("node scripts/automatic-release.mjs authorize"));
    assert!(authorize.contains("ref: ${{ github.workflow_sha }}"));
    let version = job_block(&wf, "version");
    assert!(version.contains("ref: ${{ needs.authorize.outputs.sha }}"));
    assert!(version.contains("automatic-release.mjs reserve"));
    for name in ["gates", "deny", "package", "package-gui", "publish"] {
        let job = job_block(&wf, name);
        assert!(job.contains("if: needs.version.outputs.release == 'true'"));
        assert!(job.contains("ref: ${{ needs.version.outputs.sha }}"));
    }
    let script = read(&root, "scripts/automatic-release.mjs");
    assert!(
        script.contains("workflow_id !== workflow.id")
            && script.contains("run.path !== workflow.path")
    );
    assert!(script.contains("ancestor(root, sourceSha, 'origin/main')"));
}

#[test]
fn the_version_free_download_urls_still_answer_from_the_published_release() {
    // Scenario: La última release publicada sigue resolviendo
    // the published surfaces link `releases/latest/download/<stable-name>`, and
    // the only path that can move what that URL resolves to is the release
    // workflow: a workflow artifact has no stable URL and never enters a release.
    let root = repo_root();
    let build = executable_lines(&read(&root, ".github/workflows/build.yml"));
    assert!(
        !build.contains("releases/latest"),
        "the integration build neither writes nor claims the latest-release URL"
    );

    for surface in ["README.md", "LEEME.md"] {
        let text = read(&root, surface);
        for asset in [
            "meltemi-desktop-Windows.msi",
            "meltemi-desktop-macOS.dmg",
            "meltemi-desktop-Linux.deb",
            "meltemi-Windows.zip",
            "meltemi-macOS.tar.gz",
            "meltemi-Linux.tar.gz",
        ] {
            assert!(
                text.contains(&format!("releases/latest/download/{asset}")),
                "{surface} links `{asset}` at the version-free latest-release URL"
            );
            // The same stable name the integration build produces — which is why
            // the two paths must never share a destination.
            assert!(
                build.contains(asset),
                "the integration build rehearses `{asset}` under its stable name"
            );
        }
    }
}

#[test]
fn an_unsigned_build_says_so_where_it_is_downloaded_and_inside_itself() {
    // Scenario: Aviso de build sin firmar donde se descarga
    // Scenario: El artefacto lleva su propio aviso
    // one text, written once in the tree, reaching the run page and the artifact.
    let root = repo_root();
    let notice = read(&root, "scripts/unsigned-build-notice.txt");
    let build = read(&root, ".github/workflows/build.yml");

    // What it must say: which guarantees are absent, and where to go instead.
    assert!(
        notice.contains("UNSIGNED BUILD") && notice.contains("NOT A RELEASE"),
        "the notice names what this is before anything else"
    );
    for absence in [
        "No signature",
        "No provenance attestation",
        "No publication",
    ] {
        assert!(
            notice.contains(absence),
            "the notice declares `{absence}`: absence is the whole message"
        );
    }
    assert!(
        notice.contains("releases/latest"),
        "and points at the published release as the way to install"
    );
    // The one file most likely to be misread: a SHA256SUMS with no signature
    // beside it looks like verification and is only a manifest.
    let flat = notice.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("It is not signed")
            && flat.contains("do not read it as verification of origin"),
        "the notice disarms its own checksums file"
    );

    // Both destinations, from that same file — never retyped into the YAML.
    assert!(
        build.contains("cat scripts/unsigned-build-notice.txt >> \"$GITHUB_STEP_SUMMARY\""),
        "the notice reaches the run page, which is where the download button is"
    );
    assert!(
        build.contains("cp scripts/unsigned-build-notice.txt dist/UNSIGNED-BUILD.txt"),
        "and travels inside the artifact, which is what survives the download"
    );

    // And the documentation tells the two paths apart for whoever arrives here
    // instead of at a run page.
    let doc = read(&root, "docs/release.md");
    let doc_flat = doc.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        doc.contains(".github/workflows/build.yml"),
        "docs/release.md names the integration workflow"
    );
    assert!(
        doc_flat.contains("not distribution"),
        "and says a run artifact is not distribution"
    );
    assert!(
        doc.contains("UNSIGNED-BUILD.txt"),
        "the user guide names the notice in a temporary build"
    );
    let maintenance = read(&root, "docs/operations/release-pipeline.md");
    assert!(maintenance.contains("permissions: contents: read"));
    let spanish = read(&root, "docs/es/release.md")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        spanish.contains("no es una distribución") && spanish.contains("UNSIGNED-BUILD.txt"),
        "the complete Spanish guide carries the same distribution distinction"
    );
}

#[test]
fn the_release_pipeline_gates_and_budget_abort() {
    // Scenario: Presupuesto excedido aborta
    // the budget gate exits non-zero.
    let wf = read(&repo_root(), ".github/workflows/release.yml");
    assert!(
        wf.contains("automatic-release.mjs reserve"),
        "a release originates from the gate's answer, not from a tag"
    );
    for gate in ["cargo fmt", "clippy", "cargo test", "cargo-deny"] {
        assert!(wf.contains(gate), "the pipeline runs the `{gate}` gate");
    }
    assert!(
        wf.contains("MELTEMI_TUI_BUDGET_BYTES") && wf.contains("exit 1"),
        "the TUI size budget gate aborts the release when exceeded"
    );
    // The bundled ACP adapters travel in every archive, so their size is part
    // of what a user downloads and is gated like everything else that ships.
    assert!(
        wf.contains("MELTEMI_ADAPTER_BUDGET_BYTES"),
        "the bundled adapters have a size budget of their own"
    );
    // The three platforms.
    for os in ["ubuntu-latest", "macos-latest", "windows-latest"] {
        assert!(wf.contains(os), "the pipeline builds on {os}");
    }
}

#[test]
fn every_workflow_script_stays_inside_its_block() {
    // A `run: |` body is a YAML block scalar: one line at column 0 ends the
    // block and the whole workflow stops parsing, which GitHub reports as a run
    // with no jobs and no log — an expensive way to learn about a shell heredoc.
    // Cheap structural check, no YAML parser and so no new dependency.
    let root = repo_root();
    let dir = root.join(".github/workflows");
    let mut checked = 0;
    for entry in std::fs::read_dir(&dir).expect("the workflows directory exists") {
        let path = entry.expect("readable entry").path();
        if path.extension().is_none_or(|ext| ext != "yml") {
            continue;
        }
        checked += 1;
        let name = path.file_name().expect("named file").to_string_lossy();
        let text = std::fs::read_to_string(&path).expect("readable workflow");
        let mut block: Option<usize> = None;
        for (number, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue; // blank lines belong to whatever block is open
            }
            let indent = line.len() - line.trim_start().len();
            if let Some(opened) = block {
                if indent > opened {
                    continue; // body of the block, correctly indented
                }
                assert!(
                    indent > 0,
                    "{name}:{} leaves its block scalar at column 0: {line:?}",
                    number + 1
                );
                block = None; // the block ended on a sibling key
            }
            if line.trim_end().ends_with(": |") {
                block = Some(indent);
            }
        }
    }
    assert!(checked >= 2, "both workflows are linted, found {checked}");
}

#[test]
fn a_download_is_verified_by_its_checksum_and_the_workflow_that_published_it() {
    // Scenario: Verificación por el usuario
    // Two steps: the checksum, and the attestation of an artifact pinned to the
    // release workflow. The anchor is the workflow's identity, never the text of
    // a release page (release-con-el-push D3).
    let doc = read(&repo_root(), "docs/release.md");
    let flat = doc.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(doc.contains("sha256sum --check"), "step 1 is the checksum");
    assert!(
        doc.contains("gh attestation verify meltemi-Linux.tar.gz --repo askenaz-dev/meltemi"),
        "step 2 verifies an artifact"
    );
    assert!(
        doc.contains("--signer-workflow askenaz-dev/meltemi/.github/workflows/release.yml"),
        "step 2 pins the release workflow as the signer"
    );
    assert!(
        !doc.contains("gh attestation verify SHA256SUMS"),
        "the checksums file is not a subject of the attestation, so it is not what is verified"
    );
    assert!(
        flat.contains("The trust anchor is the identity of the workflow")
            && flat.contains("Never take the anchor, or any key, from the text of a release page"),
        "the anchor is the workflow identity, and never comes from the page it authenticates"
    );
}

#[test]
fn the_release_is_attested_and_published_with_nothing_attached_afterwards() {
    // Scenario: Procedencia publicada con la release
    // Scenario: Nada se adjunta tras publicar
    // One attestation over the merged SHA256SUMS, its bundle kept as an asset,
    // everything uploaded to a draft, and the draft published last: with
    // immutable releases nothing can be attached afterwards (release-con-el-push
    // D3, D4).
    let root = repo_root();
    let wf = read(&root, ".github/workflows/release.yml");
    let publish = job_block(&wf, "publish");
    let attest_line = publish
        .lines()
        .find(|line| line.contains("uses: actions/attest@"))
        .expect("the publish job carries the actions/attest step");
    let pin = attest_line
        .split('@')
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .expect("a ref after the @");
    assert!(
        pin.len() == 40 && pin.chars().all(|c| c.is_ascii_hexdigit()),
        "actions/attest is pinned to a full commit, found `{pin}`"
    );
    assert!(
        publish.contains("subject-checksums: release-assets/SHA256SUMS"),
        "the attestation subjects are the entries of the merged SHA256SUMS"
    );
    assert!(
        publish.contains("cp \"$BUNDLE\" release-assets/attestation.sigstore.json")
            && publish.contains("${{ steps.attest.outputs.bundle-path }}"),
        "the attestation bundle is kept as an asset of the release"
    );
    let at = |needle: &str| {
        publish
            .find(needle)
            .unwrap_or_else(|| panic!("the publish job has `{needle}`"))
    };
    let order = [
        at("Merge artifacts under one checksum file"),
        at("uses: actions/attest@"),
        at("Keep the attestation bundle as an asset"),
        at("node scripts/automatic-release.mjs publish"),
    ];
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "merge, attest, keep the bundle, create the draft, upload, publish: in that order {order:?}"
    );
    let script = read(&root, "scripts/automatic-release.mjs");
    let upload = script
        .find("remote.upload(plan.tag)")
        .expect("upload before publish");
    let finish = script
        .find("remote.finish(draft.id, promote)")
        .expect("publication last");
    assert!(upload < finish);
    for permission in [
        "contents: write",
        "id-token: write",
        "attestations: write",
        "artifact-metadata: write",
    ] {
        assert!(
            publish.contains(permission),
            "the publish job grants `{permission}`"
        );
    }
    // The published verification command pins the workflow identity.
    let doc = read(&root, "docs/release.md");
    assert!(
        doc.contains("gh attestation verify") && doc.contains("--signer-workflow"),
        "docs/release.md publishes the provenance verification command"
    );
}

#[test]
fn a_rerun_finishes_a_half_published_release_instead_of_starting_another() {
    // Scenario: Reintento conserva versión
    let root = repo_root();
    let ci = read(&root, ".github/workflows/ci.yml");
    assert!(ci.contains("node --test scripts/automatic-release.test.mjs"));
    let wf = read(&root, ".github/workflows/release.yml");
    assert!(job_block(&wf, "version").contains("automatic-release.mjs reserve"));
    assert!(job_block(&wf, "publish").contains("automatic-release.mjs publish"));
    let script = read(&root, "scripts/automatic-release.mjs");
    assert!(script.contains("existing && !existing.draft"));
    assert!(script.contains("existing ?? remote.create(plan)"));
    assert!(!script.contains("git/refs/tags/")); // no ref update/force API
}

#[test]
fn the_notes_come_from_the_reserved_source_range() {
    // Scenario: Fuente y binario son reproducibles
    let root = repo_root();
    let wf = read(&root, ".github/workflows/release.yml");
    assert!(job_block(&wf, "version").contains("path: release-notes.md"));
    assert!(job_block(&wf, "version").contains("path: release-manifest.json"));
    assert!(job_block(&wf, "publish").contains("name: release-notes"));
    let script = read(&root, "scripts/automatic-release.mjs");
    assert!(script.contains("--format=- %h %s"));
    assert!(script.contains("plan.baseTag") && script.contains("plan.sourceSha"));
}

#[test]
fn publication_credentials_live_only_in_the_release_environment() {
    // Scenario: Credenciales solo en el entorno de publicación
    // A job that reads a secret runs in the `release` environment, which admits
    // main only; no other job of any workflow names a secret
    // (release-con-el-push D5).
    for (name, text) in workflows(&repo_root()) {
        let jobs: Vec<String> = text
            .lines()
            .skip_while(|line| line.trim_end() != "jobs:")
            .skip(1)
            .filter(|line| {
                line.starts_with("  ")
                    && !line.starts_with("   ")
                    && !line.trim_start().starts_with('#')
                    && line.trim_end().ends_with(':')
            })
            .map(|line| line.trim().trim_end_matches(':').to_string())
            .collect();
        for job in jobs {
            let block = executable_lines(&job_block(&text, &job));
            if block.contains("secrets.MELTEMI_ANDROID_SIGNING_BUNDLE") {
                assert_eq!(name, "release.yml");
                assert_eq!(job, "sign-android");
                assert!(block.contains("environment: signing"));
                assert_eq!(block.matches("secrets.").count(), 1);
                for forbidden in [
                    "actions/checkout",
                    "cargo ",
                    "npm ",
                    "npx ",
                    "tauri ",
                    "node ",
                ] {
                    assert!(!block.contains(forbidden), "signing job runs {forbidden}");
                }
            } else if block.contains("secrets.") {
                assert!(
                    block.contains("environment: release"),
                    "{name}: the `{job}` job reads a secret outside the release environment"
                );
            }
        }
    }
    let publish = job_block(
        &read(&repo_root(), ".github/workflows/release.yml"),
        "publish",
    );
    assert!(
        publish.contains("environment: release"),
        "the publish job runs in the release environment"
    );
}

#[test]
fn installers_and_scripts_are_inside_what_the_attestation_covers() {
    // Scenario: Instalador atestiguado por plataforma
    // Scenario: Script instalador publicado y atestiguado
    // The packaging jobs upload the installers and the scripts as meltemi-*
    // artifacts, the publish job takes every meltemi-* artifact into the merged
    // SHA256SUMS, and the attestation's subjects are that file's entries.
    let wf = read(&repo_root(), ".github/workflows/release.yml");
    let core = job_block(&wf, "package");
    assert!(
        core.contains("cp scripts/install.sh scripts/install.ps1 dist/")
            && core.contains("name: meltemi-${{ runner.os }}"),
        "the core packaging job ships both installer scripts as a meltemi-* artifact"
    );
    let gui = job_block(&wf, "package-gui");
    assert!(
        gui.contains("name: meltemi-gui-${{ runner.os }}"),
        "the GUI job ships each platform's installer as a meltemi-* artifact"
    );
    let publish = job_block(&wf, "publish");
    assert!(
        publish.contains("pattern: meltemi-*")
            && publish.contains("find collected -type f ! -name 'SHA256SUMS'")
            && publish.contains("sha256sum * > SHA256SUMS")
            && publish.contains("subject-checksums: release-assets/SHA256SUMS"),
        "every meltemi-* artifact enters the SHA256SUMS whose entries the attestation covers"
    );
}

#[test]
fn the_attestation_scope_is_declared_without_overclaiming() {
    // Scenario: Alcance de la atestación declarado sin exagerar
    // which job mints it, what it covers, and no build-coverage claim.
    // The doc wraps its prose at will, so the phrases are asserted over
    // collapsed whitespace.
    let doc = read(&repo_root(), "docs/release.md")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        doc.contains("`publish` job"),
        "docs/release.md names the job that mints the attestation"
    );
    assert!(
        doc.contains("attests the aggregation, not each build step"),
        "docs/release.md states the honest scope: the aggregation"
    );
    assert!(
        doc.contains("does not attest the compilation"),
        "docs/release.md denies the per-artifact build claim in so many words"
    );
    assert!(
        doc.contains("is the signature of the release"),
        "the attestation is presented as what it now is: the release's signature"
    );
}

#[test]
fn the_transparency_log_is_declared_and_is_not_telemetry() {
    // Scenario: Registro público de la atestación declarado
    // what gets recorded, said by the project before a reader discovers it.
    // Collapsed whitespace, for the same reason as the scope test above.
    let doc = read(&repo_root(), "docs/release.md")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        doc.contains("transparency log"),
        "docs/release.md declares the public transparency log"
    );
    assert!(
        doc.contains("names and digests") && doc.contains("identity of the workflow"),
        "docs/release.md says what the log records"
    );
    assert!(
        doc.contains("never user data"),
        "the log entry is distinguished from telemetry: build metadata, never user data"
    );
}

#[test]
fn the_limit_of_a_workflow_signature_is_declared_with_its_controls() {
    // Scenario: Límite de la firma del workflow declarado
    // The door the manual signature used to close is named as open, and the
    // controls around it are named beside it (release-con-el-push D3, D5).
    let flat = read(&repo_root(), "docs/release.md")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        flat.contains(
            "An account with write access to this repository can publish a release that verifies"
        ),
        "the limit is written as a limit"
    );
    // Detailed CI/IaC controls are maintainer material, linked separately from
    // the installer's practical origin-verification instructions.
    let controls = read(&repo_root(), "docs/operations/release-pipeline.md")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for control in [
        "pinned by full commit",
        "read-only",
        "`release` environment",
        "successful push-to-main",
        "immutable reservations",
        "rulesets",
    ] {
        assert!(
            controls.contains(control),
            "the maintainer reference names the control `{control}`"
        );
    }
    assert!(
        controls.contains("The way back to a human step"),
        "and the way back, should the trade be revisited"
    );
}

#[test]
fn a_bad_release_is_repudiated_by_the_next_one() {
    // Scenario: Repudio de una release
    // Immutable releases cannot be corrected in place; the procedure is the
    // next version plus a dated declaration (release-con-el-push D5).
    let doc = read(&repo_root(), "docs/release.md");
    let flat = doc.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        doc.contains("## Repudiating a release"),
        "docs/release.md has the repudiation procedure"
    );
    assert!(
        flat.contains("publish the next version and to declare the bad one, with its date"),
        "repudiating is the next version plus a dated declaration"
    );
    assert!(
        doc.contains("Repudiated releases:"),
        "and keeps the list where a repudiation is declared"
    );
}

#[test]
fn a_download_verifies_offline_with_the_published_bundle() {
    // Scenario: Verificación sin red con el bundle publicado
    // The bundle travels with the release; only the trusted root comes from
    // the network, once (release-con-el-push D3).
    let root = repo_root();
    let doc = read(&root, "docs/release.md");
    assert!(
        doc.contains("gh attestation trusted-root > trusted_root.jsonl"),
        "the trusted root is downloaded once"
    );
    assert!(
        doc.contains("--bundle attestation.sigstore.json --custom-trusted-root trusted_root.jsonl"),
        "the offline command uses the published bundle and that root"
    );
    let publish = job_block(&read(&root, ".github/workflows/release.yml"), "publish");
    assert!(
        publish.contains("release-assets/attestation.sigstore.json"),
        "and the pipeline publishes the bundle under the name the documentation uses"
    );
}

#[test]
fn installers_are_auditable_and_create_the_mel_alias() {
    // Scenario: Instalación con alias
    // meltemi, meltemid, and `mel`.
    let root = repo_root();
    let sh = read(&root, "scripts/install.sh");
    assert!(
        sh.contains("SHA256SUMS") || sh.contains("sha256"),
        "unix installer verifies"
    );
    assert!(
        sh.contains("mel\""),
        "unix installer creates the `mel` alias"
    );
    assert!(sh.contains("meltemid"), "unix installer places the daemon");

    let ps = read(&root, "scripts/install.ps1");
    assert!(
        ps.contains("Get-FileHash"),
        "windows installer verifies the checksum"
    );
    assert!(
        ps.contains("mel.cmd"),
        "windows installer creates the `mel` shim"
    );
    assert!(
        ps.contains("meltemid.exe"),
        "windows installer places the daemon"
    );
    // ...on the user's PATH, which is what the scenario promises: the user PATH
    // in HKCU\Environment, written back unexpanded so the user's own
    // %VARIABLE% entries survive, and Windows told of it, so the desktop app
    // Explorer launches finds the daemon too.
    for (fragment, what) in [
        (
            "CreateSubKey(\"Environment\")",
            "opens the user environment",
        ),
        (
            "DoNotExpandEnvironmentNames",
            "reads the user PATH unexpanded",
        ),
        (
            "RegistryValueKind]::ExpandString",
            "writes it back as REG_EXPAND_SZ",
        ),
        ("@($dir) + $entries", "puts the install directory first"),
        ("SendMessageTimeout", "broadcasts the environment change"),
        (
            "$env:Path = \"$dir;$env:Path\"",
            "updates the running shell",
        ),
    ] {
        assert!(ps.contains(fragment), "windows installer {what}");
    }
    assert!(
        !ps.contains("Ensure $InstallDir is on your PATH"),
        "windows installer puts itself on the PATH instead of asking the user to"
    );
}

#[test]
fn the_bundled_adapters_ship_beside_the_daemon_on_all_three_platforms() {
    // Detection probes the daemon's own directory for a bundled layer
    // (adaptadores-propios-acp D8), so an installer that puts them anywhere
    // else — or nowhere — leaves every level-2 entry reporting a missing
    // adapter with a remedy the user cannot act on.
    let root = repo_root();
    let adapters = ["meltemi-claude-acp", "meltemi-codex-acp"];

    // Both packaging paths: the release one and the integration one
    // (artefactos-de-cada-push). An archive that rehearses the release without
    // its adapters rehearses the wrong thing.
    for workflow in [
        ".github/workflows/release.yml",
        ".github/workflows/build.yml",
    ] {
        let wf = read(&root, workflow);
        for platform in [
            "meltemi-Windows.zip",
            "meltemi-macOS.tar.gz",
            "meltemi-Linux.tar.gz",
        ] {
            let line = wf
                .lines()
                .find(|line| line.contains(platform) && !line.trim_start().starts_with('#'))
                .unwrap_or_else(|| panic!("{workflow} packages {platform}"));
            for adapter in adapters {
                assert!(
                    line.contains(adapter),
                    "{workflow}: {platform} must carry `{adapter}`: {line}"
                );
            }
        }
    }

    let sh = read(&root, "scripts/install.sh");
    let ps = read(&root, "scripts/install.ps1");
    for adapter in adapters {
        assert!(
            sh.contains(adapter),
            "the unix installer places `{adapter}` beside the daemon"
        );
        assert!(
            ps.contains(&format!("{adapter}.exe")),
            "the windows installer places `{adapter}.exe` beside the daemon"
        );
    }
    // Both installers put everything in ONE directory: the daemon's own.
    assert!(
        sh.contains("-C \"$INSTALL_DIR\""),
        "the unix installer extracts into the single install directory"
    );
    assert!(
        ps.contains("-DestinationPath $InstallDir"),
        "the windows installer expands into the single install directory"
    );

    // And the published description says so, so a manual installation lands
    // the same way as a scripted one.
    let doc = read(&root, "docs/release.md");
    for adapter in adapters {
        assert!(
            doc.contains(adapter),
            "docs/release.md names `{adapter}` among the published binaries"
        );
    }
    // Prose wraps; the fact does not.
    let flat = doc.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("same directory as the daemon"),
        "and states where they must land"
    );
}

#[test]
fn the_reserved_crates_carry_namespace_metadata() {
    // Scenario: Crates apuntan al proyecto
    // repository + description present.
    let root = repo_root();
    for crate_manifest in [
        "proto/meltemi-proto/Cargo.toml",
        "core/meltemid/Cargo.toml",
        "tui/Cargo.toml",
    ] {
        let m = read(&root, crate_manifest);
        assert!(
            m.contains("description"),
            "{crate_manifest} has a description (publishable)"
        );
        assert!(
            m.contains("repository.workspace = true") || m.contains("repository ="),
            "{crate_manifest} points at the project repository"
        );
    }
}

/// Every workflow of the repository, as `(file name, text)`, sorted by name.
fn workflows(root: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(root.join(".github").join("workflows"))
        .expect("the workflows directory is readable")
        .flatten()
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|ext| ext == "yml" || ext == "yaml")
        })
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(entry.path()).expect("a workflow is readable");
            (name, text)
        })
        .collect();
    out.sort();
    assert!(!out.is_empty(), "the repository has workflows to check");
    out
}

#[test]
fn every_action_is_pinned_by_a_full_commit_with_its_version_named() {
    // Scenario: Acción sin pinear rechazada
    // With no person between a version commit and a publication, an action
    // referenced by a tag that somebody moves would publish whatever it now
    // points at. A commit cannot be moved (release-con-el-push D5). The version
    // rides along as a comment so a reader knows what was pinned.
    let mut offenders = Vec::new();
    for (name, text) in workflows(&repo_root()) {
        for line in executable_lines(&text).lines() {
            let Some(rest) = line
                .trim_start()
                .trim_start_matches("- ")
                .strip_prefix("uses:")
            else {
                continue;
            };
            let reference = rest.split('#').next().unwrap_or("").trim();
            if reference.starts_with("./") {
                continue;
            }
            let pinned = reference.rsplit_once('@').is_some_and(|(_, at)| {
                at.len() == 40
                    && at
                        .chars()
                        .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
            });
            let named = rest.contains("# v");
            if !pinned || !named {
                offenders.push(format!("{name}: {}", rest.trim()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "every action is pinned by a full commit with its version as a comment; not so: {}",
        offenders.join("; ")
    );
}

#[test]
fn every_workflow_declares_read_only_permissions_at_the_top() {
    // Scenario: Workflow sin permisos declarados rechazado
    // A workflow that declares nothing inherits the repository default, which
    // was write; the jobs that publish raise their own (release-con-el-push D5).
    for (name, text) in workflows(&repo_root()) {
        assert!(
            text.lines().any(|line| line.trim_end() == "permissions:"),
            "{name} declares its permissions at the top"
        );
        let top: Vec<&str> = text
            .lines()
            .skip_while(|line| line.trim_end() != "permissions:")
            .skip(1)
            .take_while(|line| line.starts_with("  "))
            .map(str::trim)
            .collect();
        assert_eq!(
            top,
            ["contents: read"],
            "{name}'s top-level permissions are read-only and nothing else"
        );
    }
}

#[test]
fn the_web_is_told_after_the_release_and_only_then() {
    // Scenario: La web se redespliega tras publicar
    // Scenario: Sin publicación no hay aviso
    let notify = job_block(
        &read(&repo_root(), ".github/workflows/release.yml"),
        "notify-web",
    );
    assert!(
        notify.contains("gh workflow run deploy.yml --repo askenaz-dev/meltemi-web --ref main"),
        "the notice starts meltemi-web's deploy workflow"
    );
    let needs = notify
        .lines()
        .find(|line| line.trim_start().starts_with("needs:"))
        .expect("the notice waits for something");
    assert!(
        needs.contains("publish"),
        "the notice waits for the publication: {needs}"
    );
    assert!(notify.contains("needs.version.result == 'success'"));
    assert!(notify.contains("needs.publish.result == 'success'"));
    assert!(notify.contains("needs.version.outputs.published == 'true'"));
    assert!(
        notify.contains("environment: release") && notify.contains("secrets.WEB_DISPATCH_TOKEN"),
        "its credential lives in the release environment"
    );
}

#[test]
fn a_failed_notice_cannot_touch_the_release_and_carries_no_data() {
    // Scenario: Aviso fallido no deshace la release
    // Scenario: El aviso no lleva datos
    let wf = read(&repo_root(), ".github/workflows/release.yml");
    let notify = executable_lines(&job_block(&wf, "notify-web"));
    assert!(
        !notify.contains("gh release"),
        "the notice never touches the release it announces"
    );
    let publish = job_block(&wf, "publish");
    assert!(
        !publish.contains("notify-web"),
        "the publication does not wait for the notice, so its failure undoes nothing"
    );
    let dispatch = notify
        .lines()
        .find(|line| line.contains("gh workflow run"))
        .expect("the dispatch line");
    for field in [" -f ", " -F ", "--field", "--raw-field", "--json"] {
        assert!(
            !dispatch.contains(field),
            "the dispatch carries no data (`{field}`): {dispatch}"
        );
    }
}

#[test]
fn no_signing_key_is_kept_or_asked_for() {
    // Scenario: Ninguna clave de firma que custodiar
    // The release is signed by its workflow's attestation; no surface keeps a
    // key, asks for one, or tells anybody to sign by hand (release-con-el-push
    // D3).
    let root = repo_root();
    assert!(
        !root.join("scripts").join("sign-release.ps1").exists(),
        "the hand-signing script is gone"
    );
    for file in [
        "docs/release.md",
        "README.md",
        "LEEME.md",
        "scripts/install.sh",
        "scripts/install.ps1",
        "scripts/unsigned-build-notice.txt",
        "docs/operaciones/checklist-lanzamiento.md",
        ".github/workflows/release.yml",
        ".github/workflows/build.yml",
        ".github/workflows/ci.yml",
    ] {
        let text = read(&root, file).to_ascii_lowercase();
        for asked in ["minisign", ".minisig", "public key in docs/release.md"] {
            assert!(
                !text.contains(asked),
                "{file} still asks for a signing key (`{asked}`)"
            );
        }
    }
}

// Scenario: Instalador de escritorio normalizado antes de publicar
// Scenario: Descarga sin conocer la versión
#[test]
fn the_desktop_installers_are_renamed_to_stable_names_before_publishing() {
    let yml = read(&repo_root(), ".github/workflows/release.yml");
    let step = yml
        .split("Collect, normalize names and checksum")
        .nth(1)
        .expect("the normalization step exists");
    let body = step.split("upload-artifact").next().expect("step body");
    for stable in [
        "meltemi-desktop-Windows.msi",
        "meltemi-desktop-macOS.dmg",
        "meltemi-desktop-Linux.deb",
    ] {
        assert!(
            body.contains(stable),
            "the pipeline renames to `{stable}`: {body}"
        );
    }
    // The checksum is computed AFTER the rename, so it belongs to the stable name.
    let rename_at = body.find("normalize").expect("the rename happens");
    let sum_at = body.find("SHA256SUMS").expect("the checksum is computed");
    assert!(
        rename_at < sum_at,
        "the published checksum is the one of the stable name"
    );
    // And the core archives are named without a version too.
    let core = yml
        .split("Package and checksum")
        .nth(1)
        .expect("the packaging step")
        .split("upload-artifact")
        .next()
        .expect("step body");
    for stable in [
        "meltemi-Windows.zip",
        "meltemi-macOS.tar.gz",
        "meltemi-Linux.tar.gz",
    ] {
        assert!(
            core.contains(stable),
            "the core archive `{stable}` is stable"
        );
    }
    assert!(
        !core.contains("${{ github.ref_name }}") && !core.contains("$VERSION"),
        "no version is interpolated into an artifact name: {core}"
    );
}

// Scenario: Script instalador publicado y atestiguado
// Scenario: Instalación con alias
#[test]
fn the_installer_scripts_ship_as_attested_assets_and_create_the_alias() {
    let yml = read(&repo_root(), ".github/workflows/release.yml");
    let step = yml
        .split("Package and checksum")
        .nth(1)
        .expect("the packaging step")
        .split("upload-artifact")
        .next()
        .expect("step body");
    assert!(
        step.contains("cp scripts/install.sh scripts/install.ps1 dist/"),
        "both scripts are published as release assets: {step}"
    );
    let copy_at = step.find("cp scripts/install.sh").expect("the copy");
    let sum_at = step
        .find("sha256sum * > SHA256SUMS")
        .or_else(|| step.find("> SHA256SUMS"))
        .expect("the checksum is computed in this step");
    assert!(
        copy_at < sum_at,
        "their checksums land inside the SHA256SUMS the attestation covers (copy at {copy_at}, sum at {sum_at})"
    );
    // The alias is created by both scripts.
    let sh = read(&repo_root(), "scripts/install.sh");
    assert!(
        sh.contains("ln -sf \"$INSTALL_DIR/meltemi\" \"$INSTALL_DIR/mel\""),
        "install.sh creates the `mel` alias"
    );
    let ps1 = read(&repo_root(), "scripts/install.ps1");
    assert!(
        ps1.to_lowercase().contains("mel"),
        "install.ps1 creates the `mel` alias too"
    );
    for (name, script) in [("install.sh", &sh), ("install.ps1", &ps1)] {
        assert!(
            script.contains("meltemi") && script.contains("meltemid"),
            "{name} installs both binaries"
        );
        assert!(
            script.to_lowercase().contains("sha256"),
            "{name} verifies what it downloaded"
        );
    }
}

/// The canonical download base, declared once in `docs/release.md`.
fn canonical_base() -> String {
    let doc = read(&repo_root(), "docs/release.md");
    let line = doc
        .lines()
        .find(|line| line.starts_with("CANONICAL_DOWNLOAD_BASE="))
        .expect("docs/release.md declares CANONICAL_DOWNLOAD_BASE=<url>");
    line.trim_start_matches("CANONICAL_DOWNLOAD_BASE=")
        .trim()
        .to_string()
}

#[test]
fn one_canonical_base_names_the_repository_everywhere_a_download_starts() {
    // Scenario: Descarga sin conocer la versión
    // One base, one repository: the installers download from it, through the
    // latest-release redirector unless a version is pinned, and the crates'
    // manifest names the same repository.
    let root = repo_root();
    let base = canonical_base();
    let repository = base.trim_end_matches("/releases").to_string();
    assert_eq!(
        repository, "https://github.com/askenaz-dev/meltemi",
        "the canonical base is the project's own repository"
    );
    for script in ["scripts/install.sh", "scripts/install.ps1"] {
        let body = read(&root, script);
        assert!(
            body.contains(&format!("{repository}/releases")),
            "{script} must download from the canonical base `{base}`"
        );
        // `latest` is not a tag: the version-free download resolves through the
        // redirector, and only a pinned version uses the tagged path. Getting
        // this backwards 404s the advertised one-line install.
        assert!(
            body.contains("/latest/download"),
            "{script} must use the latest-release redirector for the default install"
        );
        assert!(
            body.contains("download/$VERSION") || body.contains("download/$version"),
            "{script} must use the tagged path only for a pinned version"
        );
        // A stale second base would silently resolve elsewhere.
        assert!(
            !body.contains("github.com/meltemi/meltemi"),
            "{script} still names a non-canonical repository"
        );
    }
    let manifest = read(&root, "Cargo.toml");
    assert!(
        manifest.contains(&format!("repository = \"{repository}\"")),
        "the workspace manifest names the canonical repository"
    );
    assert!(
        !manifest.contains("github.com/meltemi/meltemi"),
        "the workspace manifest still names a repository that is not the project's"
    );
}

// Scenario: El zip está en la release, atestiguado
// Scenario: Sin el zip no se publica
#[test]
fn the_windows_desktop_is_also_published_without_an_installer() {
    let root = repo_root();
    let yml = read(&root, ".github/workflows/release.yml");
    let step = yml
        .split("Collect, normalize names and checksum")
        .nth(1)
        .and_then(|rest| rest.split("upload-artifact").next())
        .expect("the normalization step exists");
    let zipped = step
        .find("meltemi-desktop-Windows.zip")
        .expect("the release path packages the desktop without installer");
    assert!(
        step.contains("target/release/meltemi-desktop.exe"),
        "the zip carries the executable tauri built"
    );
    assert!(
        zipped < step.find("SHA256SUMS").expect("the checksum is computed"),
        "it is zipped before the checksum, so the published SHA256SUMS and the attestation cover it"
    );
    assert!(
        step.contains("the desktop without installer was not packaged"),
        "a missing zip fails the job instead of passing unnoticed"
    );
    let script = read(&root, "scripts/automatic-release.mjs");
    let required = script
        .split("export const REQUIRED_ASSETS = [")
        .nth(1)
        .and_then(|rest| rest.split("];").next())
        .expect("the required assets are declared");
    assert!(
        required.contains("'meltemi-desktop-Windows.zip'"),
        "publishing refuses a release without it: {required}"
    );
    let build = read(&root, ".github/workflows/build.yml");
    assert!(
        build.contains("dist/meltemi-desktop-Windows.zip"),
        "the integration build rehearses it under the same stable name"
    );
    // Not an installer: the download pages never offer it.
    for surface in [
        "README.md",
        "LEEME.md",
        "docs/quickstart.md",
        "docs/es/quickstart.md",
    ] {
        assert!(
            !read(&root, surface).contains("meltemi-desktop-Windows.zip"),
            "{surface} does not offer the desktop without installer"
        );
    }
}

#[test]
fn android_packaging_keeps_the_unsigned_apk_outside_publication() {
    let root = repo_root();
    let release = read(&root, ".github/workflows/release.yml");
    let build = read(&root, ".github/workflows/build.yml");
    let package = job_block(&release, "package-android");
    let publish = job_block(&release, "publish");
    let integration = job_block(&build, "build-android");
    assert!(package.contains("name: android-unsigned"));
    assert!(package.contains("package-android.sh release"));
    assert!(publish.contains("pattern: meltemi-*"));
    assert!(!publish.contains("android-unsigned"));
    assert!(integration.contains("package-android.sh integration"));
    let budget = "MELTEMI_APK_BUDGET_BYTES";
    assert_eq!(workflow_env(&build, budget), workflow_env(&release, budget));
    let packaging = read(&root, "scripts/package-android.sh");
    assert!(packaging.contains(r#"-gt "${MELTEMI_APK_BUDGET_BYTES}""#));
    assert!(packaging.contains("exit 1"));
}

#[test]
fn the_capability_record_is_collected_with_the_attested_release_assets() {
    // Scenario: La release publica el estado atestado
    let wf = read(&repo_root(), ".github/workflows/release.yml");
    let version = job_block(&wf, "version");
    let publish = job_block(&wf, "publish");
    assert!(version.contains("capabilities --version"));
    assert!(version.contains("name: meltemi-capabilities"));
    assert!(version.contains("path: capabilities.json"));
    assert!(publish.contains("pattern: meltemi-*"));
    assert!(publish.contains("sha256sum * > SHA256SUMS"));
    assert!(publish.contains("subject-checksums: release-assets/SHA256SUMS"));
}

#[test]
fn android_publication_requires_verification_when_enabled() {
    let root = repo_root();
    let wf = read(&root, ".github/workflows/release.yml");
    let build = read(&root, ".github/workflows/build.yml");
    let sign = job_block(&wf, "sign-android");
    let verify = job_block(&wf, "verify-android-signature");
    let publish = job_block(&wf, "publish");
    assert!(!build.contains("environment: signing"));
    assert!(sign.contains("name: android-unsigned"));
    assert!(sign.contains("name: signed-android"));
    assert!(verify.contains("name: signed-android"));
    assert!(verify.contains("scripts/android-signing-cert.sha256"));
    assert!(verify.contains("Verified using v2 scheme"));
    assert!(verify.contains("Verified using v3 scheme"));
    assert!(verify.contains("versionName='$RELEASE_VERSION'"));
    assert!(verify.contains("--signed meltemi-companion-Android.apk"));
    assert!(!verify.contains("secrets."));
    assert!(publish.contains("needs.verify-android-signature.result == 'success'"));
    assert!(publish.contains(
        "vars.MELTEMI_SIGN_ANDROID != 'on' && needs.verify-android-signature.result == 'skipped'"
    ));
}

#[test]
fn the_job_that_reruns_can_only_rerun() {
    // Scenario: El job que relanza solo puede relanzar
    // The path with no person in it gains one job that raises a permission and
    // publishes nothing (maquina-que-no-llega D9). What it may do is pinned
    // here whole, comments aside: its triggers, its one job, its permissions,
    // its two steps and its bound. A second permission, a secret, another step
    // or a looser condition cannot enter without changing this text too.
    let root = repo_root();
    let wf = read(&root, ".github/workflows/retry.yml");
    let effective: Vec<&str> = wf
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .collect();
    let pinned = r#"name: Retry
on:
  workflow_run:
    workflows: [CI, Build, Release]
    types: [completed]
    branches: [main]
  workflow_dispatch:
    inputs:
      run_id:
        description: Run to examine. A dispatch reports and never re-runs
        required: true
        type: string
permissions:
  contents: read
concurrency:
  group: retry-${{ github.event_name }}-${{ github.event.workflow_run.id || inputs.run_id }}
  queue: max
jobs:
  rerun:
    name: re-run what no runner took
    if: >-
      github.event_name == 'workflow_dispatch' ||
      (github.event.workflow_run.conclusion == 'failure' &&
       github.event.workflow_run.head_branch == 'main' &&
       github.event.workflow_run.head_repository.full_name == github.repository &&
       contains(fromJSON('["push", "workflow_run", "workflow_dispatch"]'), github.event.workflow_run.event))
    runs-on: ubuntu-latest
    timeout-minutes: 60
    permissions:
      contents: read
      actions: write
      checks: read
    steps:
      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0
        with:
          ref: ${{ github.workflow_sha }}
          persist-credentials: false
      - name: Examine the run, wait, and re-run what no runner took
        env:
          GH_TOKEN: ${{ github.token }}
          RUN_ID: ${{ inputs.run_id || github.event.workflow_run.id }}
          REPORT_ONLY: ${{ github.event_name != 'workflow_run' }}
          RETRY_WAITS_MINUTES: "0 0 0 45 45 45 45 45 45 45"
        run: node scripts/rerun-unacquired.mjs"#;
    assert_eq!(
        effective.join("\n"),
        pinned,
        "retry.yml changed. What the workflow that re-runs may do is pinned \
         whole here: change both together, and say why in a change"
    );

    // What the pinned text holds, by name, so a reader of it knows what to
    // look for and a careless edit of both fails on the promise it broke.
    let writes: Vec<&str> = effective
        .iter()
        .map(|line| line.trim())
        .filter(|line| line.contains("write"))
        .collect();
    assert_eq!(
        writes,
        ["actions: write"],
        "the job that re-runs raises the permission to write runs and no other"
    );
    assert!(
        !pinned.contains("secrets"),
        "the workflow that re-runs names no secret"
    );
    assert!(
        !pinned.contains("environment"),
        "the workflow that re-runs runs in no environment"
    );
    assert!(
        !pinned.contains("pull_request") && !pinned.contains("schedule"),
        "only a run of main that ended, or a person, starts the workflow that re-runs"
    );
    let steps = effective
        .iter()
        .filter(|line| line.trim_start().starts_with("- "))
        .count();
    assert_eq!(
        steps, 2,
        "its job checks out the trusted code and runs the tested script"
    );

    // The single exception stays single: outside the release path, no other
    // workflow raises a write permission.
    for (name, text) in workflows(&root) {
        if name == "release.yml" || name == "retry.yml" {
            continue;
        }
        assert!(
            !executable_lines(&text).contains("write"),
            "{name} raises a write permission; only the jobs that publish and \
             the job that re-runs may"
        );
    }

    // The script has one way out, the release script's `api`, here called
    // `request`; it calls it in five places, four that read and one that
    // re-runs the failed jobs of the run it examined. This catches a plain or
    // careless edit. Code written to hide what it does is caught by reading the
    // diff, not by a search for words.
    let script = read(&root, "scripts/rerun-unacquired.mjs");
    let code: String = script
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let imports: Vec<&str> = code
        .lines()
        .filter(|line| line.starts_with("import "))
        .collect();
    assert_eq!(
        imports,
        [
            "import { appendFileSync } from 'node:fs';",
            "import { resolve } from 'node:path';",
            "import { setTimeout as sleep } from 'node:timers/promises';",
            "import { pathToFileURL } from 'node:url';",
            "import { api } from './automatic-release.mjs';",
        ],
        "the script that re-runs imports nothing that reaches a network or a shell"
    );
    let methods: Vec<&str> = code
        .match_indices("request(repository, ")
        .map(|(at, found)| {
            code[at + found.len()..]
                .split(',')
                .next()
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(
        methods,
        ["'GET'", "'GET'", "'GET'", "'GET'", "'POST'"],
        "the script that re-runs reads in four places and writes in one"
    );
    assert_eq!(
        code.matches("request(").count(),
        methods.len(),
        "every call to GitHub names its repository and its method in the open"
    );
    assert_eq!(
        code.matches("api(").count(),
        0,
        "and none goes around `request`"
    );
    for endpoint in [
        "request(repository, 'GET', `actions/runs/${runId}`)",
        "request(repository, 'GET', `actions/runs/${runId}/jobs?filter=latest&per_page=100&page=${page}`)",
        "request(repository, 'GET', `check-runs/${job.id}/annotations`)",
        "request(repository, 'GET', 'git/ref/heads/main')",
        "request(repository, 'POST', `actions/runs/${runId}/rerun-failed-jobs`)",
    ] {
        assert!(
            code.contains(endpoint),
            "the script that re-runs calls `{endpoint}`"
        );
    }
    for forbidden in [
        "import(",
        "require(",
        "fetch",
        "http",
        "child_process",
        "exec",
        "spawn",
        "eval(",
        "Function(",
        "globalThis",
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "DELETE",
        "PATCH",
        "PUT",
        "/cancel",
        "dispatches",
        "approve",
    ] {
        assert!(
            !code.contains(forbidden),
            "the script that re-runs must not contain `{forbidden}`"
        );
    }
    // And it writes only when told so in one exact word.
    assert!(code.contains("const reportOnly = env.REPORT_ONLY !== 'false';"));

    // Its tests run in CI beside the release script's.
    let ci = read(&root, ".github/workflows/ci.yml");
    assert!(ci.contains("scripts/rerun-unacquired.test.mjs"));
}

#[test]
fn the_rule_that_reruns_is_proven_by_its_own_tests() {
    // Scenario: Un trabajo sin máquina se relanza
    // Scenario: Un trabajo que ejecutó un paso no se relanza
    // Scenario: Un fallo real junto a un trabajo sin máquina no se relanza
    // Scenario: Una ejecución cancelada no se relanza
    // Scenario: Un build que ya no es el último no se relanza
    // Scenario: Sin la declaración de la plataforma no se relanza
    // Scenario: Otra rama u otro repositorio no se relanzan
    // Scenario: El máximo agotado se declara
    // Scenario: Un relanzamiento hecho por una persona cuenta
    // Scenario: Si alguien ya la relanzó no se relanza otra vez
    // Scenario: Cada decisión queda escrita
    // Scenario: El ensayo no relanza
    // The rule is a script, and its proof is that script's own tests under
    // Node's runner, as with the release script. This test holds the link: CI
    // runs them, each scenario still has its test there, and the proofs the
    // rule asks for are still in the code.
    //
    // Scenario: La publicación sigue al relanzamiento que termina en verde
    // That one no test can prove: whether GitHub starts the release after a
    // re-run made by the workflow ends green is seen only when it happens. It
    // happened on 2026-12-24 and is written down with its hours; the Node test
    // of the same name proves the half that is code, and this test holds the
    // note in place (maquina-que-no-llega D8, task 4.3).
    let root = repo_root();
    let ci = read(&root, ".github/workflows/ci.yml");
    assert!(
        ci.contains(
            "node --test scripts/automatic-release.test.mjs scripts/rerun-unacquired.test.mjs"
        ),
        "CI runs the tests of the rule that re-runs"
    );
    let tests = read(&root, "scripts/rerun-unacquired.test.mjs");
    for scenario in [
        "Un trabajo sin máquina se relanza",
        "Un trabajo que ejecutó un paso no se relanza",
        "Un fallo real junto a un trabajo sin máquina no se relanza",
        "Una ejecución cancelada no se relanza",
        "Un build que ya no es el último no se relanza",
        "Sin la declaración de la plataforma no se relanza",
        "Otra rama u otro repositorio no se relanzan",
        "El máximo agotado se declara",
        "Un relanzamiento hecho por una persona cuenta",
        "Si alguien ya la relanzó no se relanza otra vez",
        "Cada decisión queda escrita",
        "El ensayo no relanza",
    ] {
        assert!(
            tests.contains(&format!("// Scenario: {scenario}\ntest(")),
            "the scenario «{scenario}» has its test in scripts/rerun-unacquired.test.mjs"
        );
    }
    assert!(tests.contains(
        "// Scenario: La publicación sigue al relanzamiento que termina en verde\ntest("
    ));
    let seen = read(
        &root,
        "docs/qa/2026-12-24-maquina-que-no-llega-primer-caso.md",
    );
    assert!(
        seen.contains("Arrancó sola") && seen.contains("`v0.2.62`"),
        "the note of the first real case says that the release followed by itself"
    );
    let script = read(&root, "scripts/rerun-unacquired.mjs");
    for proof in [
        // The three things a job must show to count as never taken.
        "job.conclusion === 'cancelled'",
        "job.steps.length === 0",
        "(job.runner_id === 0 || job.runner_id === null)",
        "(job.runner_name === '' || job.runner_name === null)",
        "note?.annotation_level === 'failure'",
        "export const NOT_ACQUIRED = 'not acquired by Runner';",
        // The run it may touch, and what stops it.
        "run.head_branch !== 'main'",
        "run.conclusion !== 'failure'",
        "!['success', 'skipped'].includes(job.conclusion)",
        "tip !== run.head_sha",
        "attempt > waits.length",
        // After the wait the run is read again, and a report never writes.
        "seen.run.run_attempt !== attempt",
        "verdict.action === 'rerun' && !reportOnly",
    ] {
        assert!(
            script.contains(proof),
            "the rule that re-runs still checks `{proof}`"
        );
    }
}
