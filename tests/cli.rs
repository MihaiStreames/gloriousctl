use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn config(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.toml"))
}

// success, stdout, stderr
fn gloriousctl(config: &PathBuf, args: &str) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_gloriousctl"))
        .arg("--config")
        .arg(config)
        .args(args.split(' '))
        .output()
        .unwrap();

    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn a_dry_run_prints_every_packet_and_saves_nothing() {
    let path = config("dry-run");

    for (args, lines) in [
        ("--dry-run apply", 3 * 3 + 1),
        ("--dry-run -m o2 --via dongle apply", 3 * 8 + 1),
        ("--dry-run -m o apply", 3 * 8 + 2 + 2),
        ("--dry-run -m o -p 2 apply", 8 + 2 + 2),
        ("--dry-run -m o status", 2),
    ] {
        let (ok, stdout, stderr) = gloriousctl(&path, args);
        assert!(ok, "{args}: {stderr}");
        assert_eq!(stdout.lines().count(), lines, "{args}:\n{stdout}");
        assert!(!path.exists(), "{args}");
    }
}

#[test]
fn a_dry_run_of_the_firmware_check_contacts_nobody() {
    let (ok, stdout, _) = gloriousctl(&config("firmware"), "--dry-run -m o2 firmware");
    assert!(ok);
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    assert!(stdout.contains("GET https://"), "{stdout}");
}

#[test]
fn a_broken_config_stops_commands_but_not_list() {
    let path = config("broken");
    fs::write(&path, "[model_x]\n").unwrap();

    for args in ["show", "--dry-run apply"] {
        let (ok, _, stderr) = gloriousctl(&path, args);
        assert!(!ok && stderr.contains("broken.toml"), "{args}: {stderr}");
    }

    let (ok, _, stderr) = gloriousctl(&path, "list");
    assert!(ok, "{stderr}");
}

#[test]
fn wrong_arguments_are_refused() {
    let path = config("arguments");

    for args in [
        "--dry-run dpi --stages fast",
        "--dry-run dpi --stages 125",
        "--dry-run led --brightness 101",
        "--dry-run led --wireless-brightness 5 --same-brightness",
        "--dry-run perf --polling 300",
        "--dry-run -p 4 apply",
        "--dry-run -m x apply",
        "--dry-run -m o2 status",
        "--dry-run -m o watch",
    ] {
        let (ok, stdout, stderr) = gloriousctl(&path, args);
        assert!(
            !ok && stdout.is_empty() && !stderr.is_empty(),
            "{args}: {stdout}{stderr}"
        );
    }
}
