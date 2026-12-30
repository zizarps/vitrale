//! Runs the real binary with an isolated data directory.

#![allow(
    clippy::expect_used,
    reason = "test helpers are outside #[test] functions"
)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn run(data: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_optimizer"))
        .args(arguments)
        .env("OPTIMIZER_DATA_DIR", data)
        .output()
        .expect("run optimizer")
}

fn json(output: &Output) -> Value {
    assert!(output.status.success(), "{output:?}");
    let value: Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
    assert_eq!(value["contract_version"], 1);
    value["data"].clone()
}

#[test]
fn reading_commands_leave_no_files() {
    let home = tempfile::tempdir().expect("tempdir");
    let data = home.path().join("data");
    let info = json(&run(&data, &["info", "--json"]));
    assert!(info["cpu"]["logical_cores"].as_u64() > Some(0));
    let status = json(&run(&data, &["status", "--window", "300", "--json"]));
    assert_eq!(status["cpu"]["usage_percent"]["status"], "available");
    json(&run(&data, &["config", "show", "--json"]));
    assert!(!data.exists());
}

#[test]
fn monitor_prints_one_json_document_per_line() {
    let home = tempfile::tempdir().expect("tempdir");
    let output = run(
        home.path(),
        &["monitor", "--interval", "300", "--count", "2", "--json"],
    );
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).expect("utf-8");
    let times: Vec<u64> = text
        .lines()
        .map(|line| {
            serde_json::from_str::<Value>(line).expect("line")["data"]["timestamp_ms"]
                .as_u64()
                .expect("timestamp")
        })
        .collect();
    assert_eq!(times.len(), 2);
    assert!(times[1] > times[0]);
}

#[test]
fn processes_can_be_filtered_and_nested() {
    let home = tempfile::tempdir().expect("tempdir");
    let list = json(&run(
        home.path(),
        &[
            "processes",
            "--window",
            "200",
            "--filter",
            "optimizer",
            "--json",
        ],
    ));
    assert!(!list.as_array().expect("array").is_empty());
    let tree = json(&run(
        home.path(),
        &["processes", "--window", "200", "--tree", "--json"],
    ));
    assert!(tree[0]["children"].is_array());
}

#[test]
fn settings_persist_between_runs() {
    let home = tempfile::tempdir().expect("tempdir");
    let set = run(
        home.path(),
        &["config", "set", "monitoring.interval_ms", "500"],
    );
    assert!(set.status.success());
    let config = json(&run(home.path(), &["config", "show", "--json"]));
    assert_eq!(config["monitoring"]["interval_ms"], 500);
}

#[test]
fn rejected_setting_is_explained_and_not_saved() {
    let home = tempfile::tempdir().expect("tempdir");
    let output = run(
        home.path(),
        &["config", "set", "monitoring.interval_ms", "5", "--json"],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error: Value = serde_json::from_slice(&output.stderr).expect("JSON error");
    assert_eq!(error["error"]["code"], "invalid_value");
    assert_eq!(error["error"]["message"]["params"]["value"], "5");
    assert!(!home.path().join("config.toml").exists());
}

#[test]
fn damaged_configuration_stops_without_overwriting() {
    let home = tempfile::tempdir().expect("tempdir");
    let path = home.path().join("config.toml");
    fs::write(&path, "not toml [").expect("write");
    let output = run(home.path(), &["config", "set", "language", "es"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(fs::read_to_string(&path).expect("read"), "not toml [");
}

#[test]
fn language_setting_changes_the_text() {
    let home = tempfile::tempdir().expect("tempdir");
    let mut seen = Vec::new();
    for (language, expected) in [("en", "Architecture"), ("es", "Arquitectura")] {
        assert!(
            run(home.path(), &["config", "set", "language", language])
                .status
                .success()
        );
        let text = String::from_utf8(run(home.path(), &["info"]).stdout).expect("utf-8");
        assert!(text.contains(expected), "{text}");
        seen.push(text);
    }
    assert_ne!(seen[0], seen[1]);
}

#[test]
fn log_file_is_written_only_when_enabled() {
    let home = tempfile::tempdir().expect("tempdir");
    run(home.path(), &["config", "show"]);
    assert!(!home.path().join("logs").exists());
    run(home.path(), &["config", "set", "logging.file", "debug"]);
    run(home.path(), &["config", "show"]);
    assert!(home.path().join("logs").join("optimizer.log").exists());
}

#[test]
fn previews_change_nothing() {
    let home = tempfile::tempdir().expect("tempdir");
    let data = home.path().join("data");
    let all = json(&run(&data, &["optimizations", "--json"]));
    assert!(!all.as_array().expect("array").is_empty());
    let preview = json(&run(&data, &["apply", "--profile", "privacy", "--json"]));
    assert!(!preview.as_array().expect("array").is_empty());
    json(&run(&data, &["clean", "--json"]));
    json(&run(&data, &["startup", "list", "--json"]));
    json(&run(&data, &["apps", "--json"]));
    json(&run(&data, &["diagnose", "--window", "300", "--json"]));
    assert_eq!(
        json(&run(&data, &["history", "--json"])),
        Value::Array(vec![])
    );
    assert!(!data.exists());
}

#[test]
fn unknown_items_are_refused() {
    let home = tempfile::tempdir().expect("tempdir");
    for arguments in [
        &["apply", "nothing", "--yes", "--json"][..],
        &["apply", "nothing", "--json"],
        &["restore", "nothing", "--json"],
        &["clean", "C:/", "--json"],
        &["startup", "disable", "nothing", "--json"],
    ] {
        let output = run(home.path(), arguments);
        assert_eq!(output.status.code(), Some(1), "{arguments:?}");
        let error: Value = serde_json::from_slice(&output.stderr).expect("JSON error");
        // A build server may run the tests as an administrator.
        let code = error["error"]["code"].as_str().expect("code");
        assert!(["unknown_item", "elevated"].contains(&code), "{code}");
    }
}

#[test]
fn games_can_be_added_and_removed() {
    let home = tempfile::tempdir().expect("tempdir");
    json(&run(home.path(), &["games", "add", "game.exe", "--json"]));
    json(&run(home.path(), &["games", "add", "game.exe", "--json"]));
    let games = json(&run(home.path(), &["games", "list", "--json"]));
    assert_eq!(games.as_array().expect("array").len(), 1);
    assert!(
        !run(home.path(), &["games", "add", "a/game.exe"])
            .status
            .success()
    );
    json(&run(
        home.path(),
        &["games", "remove", "game.exe", "--json"],
    ));
    assert!(
        !run(home.path(), &["games", "remove", "game.exe"])
            .status
            .success()
    );
}
