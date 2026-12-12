// SPDX-License-Identifier: Apache-2.0

#[allow(dead_code)]
mod common;

use std::{fs, path::Path, process::Command};

use meltemi_release::{Version, capabilities::CapabilityRecord};

const SOURCE: &str = r#"
[[capability]]
id = "phone"
state = "published"
name = { en = "Mobile companion", es = "Compañero móvil" }
note = { en = "Android", es = "Android" }
assets = ["meltemi-Android.apk"]
changes = ["phone-release"]
"#;

fn fixture(case: &str, source: &str, workflow: &str) -> std::path::PathBuf {
    let root = common::scratch(case);
    for directory in ["docs", ".github/workflows", ".meltemi/changes/archive"] {
        fs::create_dir_all(root.join(directory)).unwrap();
    }
    fs::write(root.join("docs/capacidades.toml"), source).unwrap();
    fs::write(root.join(".github/workflows/release.yml"), workflow).unwrap();
    root
}

fn check(root: &Path) -> Result<(), String> {
    CapabilityRecord::read(root)?.check(root)
}

#[test]
fn published_requires_the_exact_name_in_the_workflow() {
    // Scenario: Publicada exige su artefacto
    let root = fixture(
        "missing-asset",
        SOURCE,
        "# meltemi-Android.apk\nrun: cp meltemi-Android.apk.tmp dist/",
    );
    assert_eq!(
        check(&root).unwrap_err(),
        "phone: release.yml does not produce meltemi-Android.apk"
    );

    let source = SOURCE.replace("meltemi-Android.apk", "meltemi-Windows.apk");
    let root = fixture(
        "asset-platform",
        &source,
        "run: cp artifact.apk dist/meltemi-${{ runner.os }}.apk",
    );
    check(&root).unwrap();
}

#[test]
fn in_development_requires_an_active_change() {
    // Scenario: En desarrollo nombra su change abierta
    let source = SOURCE.replace("published", "in-development");
    let root = fixture("open-change", &source, "");
    assert_eq!(check(&root).unwrap_err(), "phone: no named change is open");
    fs::create_dir(root.join(".meltemi/changes/phone-release")).unwrap();
    check(&root).unwrap();
}

#[test]
fn not_yet_disallows_archived_changes_and_published_assets() {
    // Scenario: Todavía no con su change archivada falla
    let source = SOURCE.replace("published", "not-yet");
    let root = fixture(
        "future-change",
        &source,
        "run: cp meltemi-Android.apk dist/",
    );
    assert_eq!(
        check(&root).unwrap_err(),
        "phone: release.yml already produces meltemi-Android.apk"
    );
    fs::create_dir(root.join(".meltemi/changes/archive/2026-12-12-phone-release")).unwrap();
    assert_eq!(
        check(&root).unwrap_err(),
        "phone: phone-release is archived"
    );
}

#[test]
fn both_languages_and_unique_ids_are_required() {
    // Scenario: Un texto en un solo idioma falla
    let source = SOURCE.replace(" es = \"Android\"", " es = \" \"");
    let root = fixture("missing-translation", &source, "");
    assert_eq!(check(&root).unwrap_err(), "phone: note.es is missing");

    let root = fixture(
        "duplicate-id",
        &SOURCE.repeat(2),
        "run: cp meltemi-Android.apk dist/",
    );
    assert!(
        check(&root)
            .unwrap_err()
            .contains("duplicate capability id")
    );
}

#[test]
fn json_reports_signatures_only_for_explicitly_verified_assets() {
    // Scenario: Sin firma verificada no se declara firmado
    let root = fixture("signatures", SOURCE, "run: cp meltemi-Android.apk dist/");
    let record = CapabilityRecord::read(&root).unwrap();
    record.check(&root).unwrap();
    let version = Version::parse("0.2.47").unwrap();
    assert!(record.release_json(version, &["else.apk"]).is_err());
    for (signed, expected) in [
        (Vec::<&str>::new(), false),
        (vec!["meltemi-Android.apk"], true),
    ] {
        let text = record.release_json(version, &signed).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["version"], "0.2.47");
        assert_eq!(json["capabilities"][0]["state"], "published");
        assert_eq!(json["capabilities"][0]["name"]["es"], "Compañero móvil");
        assert_eq!(
            json["capabilities"][0]["assets"][0]["platformSigned"],
            expected
        );
    }
}

#[test]
fn check_the_checkout_record() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(env!("CARGO_BIN_EXE_meltemi-release"))
        .args(["capabilities", "--check", "--root"])
        .arg(root)
        .output()
        .expect("run meltemi-release");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_conditional_apk_keeps_its_declared_state_and_lists_only_signed_assets() {
    // Scenario: Sin informe del teléfono no se declara publicado
    // Scenario: Sin firma de publicación la release sale sin APK
    let source = SOURCE.replace("published", "in-development").replace(
        "changes = [",
        "published_note = { en = \"Android shipped\", es = \"Android publicado\" }\nchanges = [",
    );
    let root = fixture("conditional-publication", &source, "");
    fs::create_dir(root.join(".meltemi/changes/phone-release")).unwrap();
    let record = CapabilityRecord::read(&root).unwrap();
    record.check(&root).unwrap();
    let version = Version::parse("0.2.47").unwrap();

    for (signed, note) in [
        (vec![], "Android"),
        (vec!["meltemi-Android.apk"], "Android publicado"),
    ] {
        let text = record.release_json(version, &signed).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        let capability = &json["capabilities"][0];
        assert_eq!(capability["state"], "in-development");
        assert_eq!(capability["note"]["es"], note);
        let assets = capability["assets"].as_array().unwrap();
        assert_eq!(assets.len(), signed.len());
        if let [asset] = assets.as_slice() {
            assert_eq!(asset["name"], signed[0]);
            assert_eq!(asset["platformSigned"], true);
        }
    }
}
