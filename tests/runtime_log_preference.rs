//! A fresh process owns each logger. Profiles and existing log bytes are synthetic.
use std::{fs, path::Path, process::Command};
use zalo_rust::lifecycle_diagnostics as log;

#[test]
fn profile_preference_is_respected_before_writer_start() {
    const CHILD: &str = "NHEVIO_LOG_SETTING_FIXTURE";
    if let Some(profile) = std::env::var_os(CHILD) {
        log::start(Path::new(&profile));
        let status = log::status();
        assert_eq!(
            format!("{status:?}"),
            std::env::var("NHEVIO_EXPECT_STATUS").unwrap()
        );
        log::finish(true);
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let profile = dir.path();
    let settings = profile.join("app_settings.json");
    let file = profile.join("logs/NHEVIO_RUNTIME.md");
    let launch = |env: &str, expected: &str| {
        assert!(Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "profile_preference_is_respected_before_writer_start"
            ])
            .env(CHILD, profile)
            .env("NHEVIO_EXPECT_STATUS", expected)
            .env("NHEVIO_RUNTIME_LOG", env)
            .output()
            .unwrap()
            .status
            .success());
    };
    fs::write(
        &settings,
        r#"{"runtime_log_enabled":false,"ignored":"PRIVATE_FIXTURE"}"#,
    )
    .unwrap();
    launch("on", "Disabled");
    assert!(!file.exists());
    fs::write(&settings, "{}").unwrap();
    launch("on", "Active");
    let before = fs::read(&file).unwrap();
    assert!(!before.is_empty());
    for data in [
        r#"{"runtime_log_enabled":false}"#,
        r#"{"runtime_log_enabled":"bad"}"#,
        "{",
    ] {
        fs::write(&settings, data).unwrap();
        launch(
            "on",
            if data.contains("false") {
                "Disabled"
            } else {
                "Unavailable"
            },
        );
        assert_eq!(fs::read(&file).unwrap(), before);
    }
    fs::write(
        &settings,
        r#"{"runtime_log_enabled":true,"ignored":"PRIVATE_FIXTURE"}"#,
    )
    .unwrap();
    launch("off", "Disabled");
    assert_eq!(fs::read(&file).unwrap(), before);
    launch("on", "Active");
    let after = fs::read_to_string(file).unwrap();
    assert!(after.len() > before.len() && !after.contains("PRIVATE_FIXTURE"));
}
