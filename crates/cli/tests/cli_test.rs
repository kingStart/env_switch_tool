use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

fn envshelf_cmd(config_dir: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("envshelf").unwrap();
    cmd.env("ENVSHELF_SKIP_INJECT", "1");
    cmd.arg("--config-dir").arg(config_dir);
    cmd
}

#[test]
fn init_creates_config_dir() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir)
        .arg("init")
        .assert()
        .success()
        .stdout(predicate::str::contains("Initialized envshelf"));
}

#[test]
fn group_list_empty() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir).arg("init").assert().success();

    envshelf_cmd(&config_dir)
        .args(["group", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No groups defined"));
}

#[test]
fn full_workflow_create_set_enable_status() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    // Init
    envshelf_cmd(&config_dir).arg("init").assert().success();

    // Create group
    envshelf_cmd(&config_dir)
        .args(["group", "create", "java", "-d", "Java 17", "-p", "10"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Created group: java"));

    // Set variables
    envshelf_cmd(&config_dir)
        .args([
            "set",
            "java",
            "JAVA_HOME=/usr/lib/jvm/java-17",
            "+PATH=/usr/lib/jvm/java-17/bin",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Updated 2 variable(s)"));

    // Show group
    envshelf_cmd(&config_dir)
        .args(["group", "show", "java"])
        .assert()
        .success()
        .stdout(predicate::str::contains("JAVA_HOME = /usr/lib/jvm/java-17"))
        .stdout(predicate::str::contains("[prepend]"));

    // Enable
    envshelf_cmd(&config_dir)
        .args(["enable", "java"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Enabled: java"));

    // Status
    envshelf_cmd(&config_dir)
        .args(["status"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Active groups: java"))
        .stdout(predicate::str::contains("JAVA_HOME = /usr/lib/jvm/java-17"));

    // Group list shows active
    envshelf_cmd(&config_dir)
        .args(["group", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[ON]"));

    // Disable
    envshelf_cmd(&config_dir)
        .args(["disable", "java"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Disabled: java"));

    // Status shows empty
    envshelf_cmd(&config_dir)
        .args(["status"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No active groups"));
}

#[test]
fn enable_nonexistent_group_fails() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");
    envshelf_cmd(&config_dir).arg("init").assert().success();

    envshelf_cmd(&config_dir)
        .args(["enable", "nope"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn shell_init_bash_outputs_hook() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir)
        .args(["shell", "init", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("__envshelf_hook"))
        .stdout(predicate::str::contains("PROMPT_COMMAND"));
}

#[test]
fn shell_init_pwsh_outputs_hook() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir)
        .args(["shell", "init", "pwsh"])
        .assert()
        .success()
        .stdout(predicate::str::contains("__envshelf_hook"))
        .stdout(predicate::str::contains("active.ps1"));
}

#[test]
fn unset_variable_from_group() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    envshelf_cmd(&config_dir)
        .args(["group", "create", "test"])
        .assert()
        .success();
    envshelf_cmd(&config_dir)
        .args(["set", "test", "KEY=value"])
        .assert()
        .success();
    envshelf_cmd(&config_dir)
        .args(["unset", "test", "KEY"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Removed 1 variable(s)"));

    envshelf_cmd(&config_dir)
        .args(["group", "show", "test"])
        .assert()
        .success()
        .stdout(predicate::str::contains("(none)"));
}

#[test]
fn delete_group() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    envshelf_cmd(&config_dir)
        .args(["group", "create", "temp"])
        .assert()
        .success();
    envshelf_cmd(&config_dir)
        .args(["group", "delete", "temp"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Deleted group: temp"));
}

#[test]
fn export_to_file_and_import() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");
    let export_file = dir.path().join("export.json");

    // Setup
    envshelf_cmd(&config_dir).arg("init").assert().success();
    envshelf_cmd(&config_dir)
        .args(["group", "create", "java", "-d", "Java", "-p", "10"])
        .assert()
        .success();
    envshelf_cmd(&config_dir)
        .args(["set", "java", "JAVA_HOME=/usr/lib/jvm"])
        .assert()
        .success();

    // Export to file
    envshelf_cmd(&config_dir)
        .args(["export", "-o"])
        .arg(&export_file)
        .assert()
        .success()
        .stdout(predicate::str::contains("Exported 1 group(s)"));

    // Verify export file content
    let content = fs::read_to_string(&export_file).unwrap();
    assert!(content.contains("\"name\": \"java\""));
    assert!(content.contains("JAVA_HOME"));

    // Import to a new config
    let config_dir2 = dir.path().join(".envshelf2");
    envshelf_cmd(&config_dir2).arg("init").assert().success();
    envshelf_cmd(&config_dir2)
        .arg("import")
        .arg(&export_file)
        .assert()
        .success()
        .stdout(predicate::str::contains("1 imported"));

    // Verify imported
    envshelf_cmd(&config_dir2)
        .args(["group", "show", "java"])
        .assert()
        .success()
        .stdout(predicate::str::contains("JAVA_HOME = /usr/lib/jvm"));
}

#[test]
fn export_to_stdout() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    envshelf_cmd(&config_dir)
        .args(["group", "create", "test"])
        .assert()
        .success();

    envshelf_cmd(&config_dir)
        .args(["export"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"version\": 2"))
        .stdout(predicate::str::contains("\"name\": \"test\""));
}

#[test]
fn import_with_overwrite() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");
    let export_file = dir.path().join("data.json");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    envshelf_cmd(&config_dir)
        .args(["group", "create", "dup", "-d", "original"])
        .assert()
        .success();

    // Write export data with same group name but different description
    let json = r#"{"version":1,"groups":[{"name":"dup","description":"updated","active":false,"priority":0,"variables":[]}]}"#;
    fs::write(&export_file, json).unwrap();

    // Default mode is skip: the local group wins
    envshelf_cmd(&config_dir)
        .arg("import")
        .arg(&export_file)
        .assert()
        .success()
        .stdout(predicate::str::contains("1 skipped"));

    // --mode overwrite replaces the local group
    envshelf_cmd(&config_dir)
        .arg("import")
        .arg(&export_file)
        .args(["--mode", "overwrite"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 overwritten"));

    // Verify overwritten
    envshelf_cmd(&config_dir)
        .args(["group", "show", "dup"])
        .assert()
        .success()
        .stdout(predicate::str::contains("updated"));
}

#[test]
fn mixed_environment_accepts_vars_and_hosts() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    envshelf_cmd(&config_dir)
        .args(["group", "create", "local"])
        .assert()
        .success();

    // Both content types on a group created with the default kind
    envshelf_cmd(&config_dir)
        .args(["set", "local", "API_URL=http://api.local"])
        .assert()
        .success();
    envshelf_cmd(&config_dir)
        .args(["hosts", "add", "local", "127.0.0.1", "api.local"])
        .assert()
        .success();

    envshelf_cmd(&config_dir)
        .args(["group", "show", "local"])
        .assert()
        .success()
        .stdout(predicate::str::contains("API_URL = http://api.local"))
        .stdout(predicate::str::contains("127.0.0.1 api.local"));
}

#[test]
fn duplicate_group_copies_content() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    envshelf_cmd(&config_dir)
        .args(["group", "create", "dev", "-d", "开发"])
        .assert()
        .success();
    envshelf_cmd(&config_dir)
        .args(["set", "dev", "KEY=val"])
        .assert()
        .success();
    envshelf_cmd(&config_dir)
        .args(["hosts", "add", "dev", "127.0.0.1", "api.local"])
        .assert()
        .success();

    envshelf_cmd(&config_dir)
        .args(["group", "duplicate", "dev", "dev-staging"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Duplicated group 'dev' -> 'dev-staging'",
        ));

    envshelf_cmd(&config_dir)
        .args(["group", "show", "dev-staging"])
        .assert()
        .success()
        .stdout(predicate::str::contains("KEY = val"))
        .stdout(predicate::str::contains("127.0.0.1 api.local"))
        .stdout(predicate::str::contains("开发"));
}

#[test]
fn duplicate_to_existing_name_fails() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    envshelf_cmd(&config_dir)
        .args(["group", "create", "a"])
        .assert()
        .success();
    envshelf_cmd(&config_dir)
        .args(["group", "create", "b"])
        .assert()
        .success();

    envshelf_cmd(&config_dir)
        .args(["group", "duplicate", "a", "b"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("already exists"));
}

#[test]
fn shell_init_bash_probes_stat_instead_of_trusting_ostype() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    // macOS with GNU coreutils installed has OSTYPE=darwin but a GNU `stat`.
    // Selecting the flag by OS name would then always read 0 and silently
    // disable live reload, so the hook must probe both forms.
    envshelf_cmd(&config_dir)
        .args(["shell", "init", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("stat -c %Y"))
        .stdout(predicate::str::contains("stat -f %m"))
        .stdout(predicate::str::contains("linux-gnu").not());
}

#[test]
fn pwsh_hook_parser_matches_writer_marker_format() {
    // The state writer emits a comment-prefixed, comma-separated marker:
    //   # __ENVSHELF_INCOMING_KEYS A,B
    // The CLI hook and the hook injected by src-tauri/src/lib.rs must both
    // parse exactly that. They previously diverged (CLI missed the leading
    // "# ", both split on space), which silently disabled key tracking.
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");

    envshelf_cmd(&config_dir)
        .args(["shell", "init", "pwsh"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            r"'^# __ENVSHELF_INCOMING_KEYS ?(.*)$'",
        ))
        .stdout(predicate::str::contains("Split(',',"));
}

#[test]
fn import_only_selected_environments() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");
    let export_file = dir.path().join("data.json");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    let json = r#"{"version":2,"groups":[
        {"name":"a","description":"","active":false,"priority":0,"variables":[],"hosts_entries":[]},
        {"name":"b","description":"","active":false,"priority":0,"variables":[],"hosts_entries":[]}
    ]}"#;
    fs::write(&export_file, json).unwrap();

    envshelf_cmd(&config_dir)
        .arg("import")
        .arg(&export_file)
        .args(["--groups", "b"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 imported"))
        .stdout(predicate::str::contains("1 skipped"));

    envshelf_cmd(&config_dir)
        .args(["group", "show", "b"])
        .assert()
        .success();
    envshelf_cmd(&config_dir)
        .args(["group", "show", "a"])
        .assert()
        .failure();
}

#[test]
fn import_rename_keeps_both_environments() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");
    let export_file = dir.path().join("data.json");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    envshelf_cmd(&config_dir)
        .args(["group", "create", "dup", "-d", "original"])
        .assert()
        .success();
    let json = r#"{"version":2,"groups":[
        {"name":"dup","description":"incoming","active":false,"priority":0,"variables":[],"hosts_entries":[]}
    ]}"#;
    fs::write(&export_file, json).unwrap();

    envshelf_cmd(&config_dir)
        .arg("import")
        .arg(&export_file)
        .args(["--mode", "rename"])
        .assert()
        .success()
        .stdout(predicate::str::contains("dup -> dup-imported"));

    envshelf_cmd(&config_dir)
        .args(["group", "show", "dup-imported"])
        .assert()
        .success()
        .stdout(predicate::str::contains("incoming"));
}

#[test]
fn import_dry_run_writes_nothing() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");
    let export_file = dir.path().join("data.json");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    let json = r#"{"version":2,"groups":[
        {"name":"dry","description":"","active":false,"priority":0,"variables":[],"hosts_entries":[]}
    ]}"#;
    fs::write(&export_file, json).unwrap();

    envshelf_cmd(&config_dir)
        .arg("import")
        .arg(&export_file)
        .arg("--dry-run")
        .assert()
        .success()
        .stdout(predicate::str::contains("Dry run"));

    envshelf_cmd(&config_dir)
        .args(["group", "show", "dry"])
        .assert()
        .failure();
}

#[test]
fn import_rejects_unknown_version() {
    let dir = TempDir::new().unwrap();
    let config_dir = dir.path().join(".envshelf");
    let export_file = dir.path().join("data.json");

    envshelf_cmd(&config_dir).arg("init").assert().success();
    let json = r#"{"version":99,"groups":[]}"#;
    fs::write(&export_file, json).unwrap();

    envshelf_cmd(&config_dir)
        .arg("import")
        .arg(&export_file)
        .assert()
        .failure()
        .stderr(predicate::str::contains("unsupported config version 99"));
}
