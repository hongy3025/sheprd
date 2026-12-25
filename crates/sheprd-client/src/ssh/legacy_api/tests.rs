use super::*;
use serde_json::json;

#[test]
fn accepts_only_a_single_untrusted_worktree_target() {
    assert_eq!(
        selector(&json!({"workspace_id": "w3", "trust_repository": false})).unwrap(),
        ("--workspace", "w3")
    );
    assert_eq!(
        selector(&json!({"cwd": "/a path/it's here"})).unwrap(),
        ("--cwd", "/a path/it's here")
    );
    for params in [
        json!({}),
        json!({"workspace_id": "w3", "cwd": "/repo"}),
        json!({"workspace_id": "w3", "trust_repository": true}),
    ] {
        assert!(selector(&params).is_err());
    }
}

#[cfg(unix)]
#[test]
fn posix_cli_passes_the_session_and_directory_as_distinct_arguments() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let bin = temp.path().join("herdr");
    std::fs::write(&bin, "#!/bin/sh\nprintf '<%s>\\n' \"$@\"\n").unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(script("my-session", "--cwd", "/a path/it's here"))
        .env("PATH", temp.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "\nherdr-remote-output-ready:1\n<--session>\n<my-session>\n<worktree>\n<list>\n<--cwd>\n</a path/it's here>\n<--json>\n"
    );
}
