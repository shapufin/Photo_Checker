use std::process::Command;

#[test]
fn unfinished_apply_and_undo_report_failure() -> Result<(), Box<dyn std::error::Error>> {
    let executable = env!("CARGO_BIN_EXE_pd");
    for command in ["apply", "undo"] {
        let status = Command::new(executable)
            .args([command, "missing.json", "--dry-run"])
            .status()?;
        assert!(!status.success(), "{command} incorrectly reported success");
    }
    Ok(())
}
