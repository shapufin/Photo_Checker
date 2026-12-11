use pd_core::Config;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn shipped_config_matches_rust_defaults() -> Result<(), Box<dyn std::error::Error>> {
    let configured: Config = toml::from_str(include_str!("../../../config/default.toml"))?;
    let defaults = Config::default();
    assert_eq!(
        toml::Value::try_from(configured)?,
        toml::Value::try_from(defaults)?
    );
    Ok(())
}

#[test]
fn unsafe_apply_settings_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let directory = std::env::temp_dir().join(format!("pd-config-{}-{unique}", std::process::id()));
    std::fs::create_dir_all(&directory)?;
    for (name, settings) in [
        ("fsync", "[apply]\nfsync = false\n"),
        ("fraction", "[apply]\nmax_fraction_of_tree = 0.26\n"),
    ] {
        let config = directory.join(format!("{name}.toml"));
        std::fs::write(&config, settings)?;
        let status = Command::new(env!("CARGO_BIN_EXE_pd"))
            .arg("--config")
            .arg(&config)
            .arg("init")
            .arg(directory.join(name))
            .status()?;
        assert!(!status.success(), "unsafe {name} setting was accepted");
    }
    Ok(())
}

#[test]
fn explicitly_missing_config_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let directory =
        std::env::temp_dir().join(format!("pd-missing-{}-{unique}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_pd"))
        .arg("--config")
        .arg(directory.join("missing.toml"))
        .arg("init")
        .arg(directory.join("output"))
        .status()?;
    assert!(!status.success());
    assert!(!directory.exists());
    Ok(())
}
