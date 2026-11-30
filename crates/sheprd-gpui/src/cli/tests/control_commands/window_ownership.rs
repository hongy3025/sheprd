use super::*;

#[test]
fn logical_window_commands_parse_with_stable_ids_and_host_scope() {
    assert_eq!(
        command(&["window", "open", "4"]),
        ControlCommand::Window(WindowCommand::Open { logical_id: 4 })
    );
    assert_eq!(
        command(&[
            "window",
            "move-space",
            "primary",
            "--to",
            "9",
            "--host",
            "host-a"
        ]),
        ControlCommand::Window(WindowCommand::MoveSpace {
            primary: "primary".into(),
            destination: 9,
            host: Some("host-a".into()),
        })
    );
    assert_eq!(
        command(&["window", "focus-space", "child", "--host", "host-b"]),
        ControlCommand::Window(WindowCommand::FocusSpace {
            space: "child".into(),
            host: Some("host-b".into()),
        })
    );
    assert_eq!(
        command(&["window", "close"]),
        ControlCommand::Window(WindowCommand::Close)
    );
    assert_eq!(
        command(&["window", "destroy", "4"]),
        ControlCommand::Window(WindowCommand::Destroy { logical_id: 4 })
    );
    assert_eq!(
        command(&["window", "rename", "  Review queue  "]),
        ControlCommand::Window(WindowCommand::Rename {
            title: "Review queue".into(),
        })
    );
    assert_eq!(
        command(&["window", "rename", "--reset"]),
        ControlCommand::Window(WindowCommand::ResetTitle)
    );
    assert_eq!(
        parse(&["window", "focus-space", "child", "--window", "12"])
            .unwrap()
            .window,
        Some(12)
    );
}

#[test]
fn logical_window_commands_reject_invalid_ids_titles_and_options() {
    for (args, error) in [
        (
            &["window", "open", "0"][..],
            CliError::InvalidValue("LOGICAL_ID"),
        ),
        (
            &["window", "destroy", "not-an-id"][..],
            CliError::InvalidValue("LOGICAL_ID"),
        ),
        (
            &["window", "move-space", "primary", "--to", "0"][..],
            CliError::InvalidValue("LOGICAL_ID"),
        ),
        (
            &["window", "move-space", "primary"][..],
            CliError::MissingValue("--to"),
        ),
        (
            &[
                "window",
                "focus-space",
                "child",
                "--host",
                "host-a",
                "--host",
                "host-b",
            ][..],
            CliError::DuplicateOption("--host"),
        ),
        (
            &["window", "rename", "   "][..],
            CliError::InvalidValue("TITLE"),
        ),
        (
            &["window", "rename", "--reset", "Review"][..],
            CliError::InvalidValue("TITLE or --reset"),
        ),
    ] {
        assert_eq!(parse(args).unwrap_err(), error, "{args:?}");
    }
}
