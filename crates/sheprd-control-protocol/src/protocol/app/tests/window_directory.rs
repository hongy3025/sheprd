use super::*;

#[test]
fn directory_reply_round_trips_open_and_closed_logical_windows() {
    let reply = Reply::WindowDirectory {
        entries: vec![
            WindowDirectoryEntry {
                logical_id: 1,
                runtime_id: Some(7),
                main: true,
                open: true,
                title: "Main".into(),
            },
            WindowDirectoryEntry {
                logical_id: 4,
                runtime_id: None,
                main: false,
                open: false,
                title: "Review".into(),
            },
        ],
    };
    let encoded = serde_json::to_string(&reply).unwrap();
    assert_eq!(serde_json::from_str::<Reply>(&encoded).unwrap(), reply);
    assert!(encoded.contains(r#""logical_id":4"#));
    assert!(encoded.contains(r#""runtime_id":null"#));
}

#[test]
fn ownership_operations_have_strict_wire_shapes() {
    for op in [
        WindowOp::Open { logical_id: 4 },
        WindowOp::MoveSpace {
            primary: "primary".into(),
            destination: 4,
            host: Some("host-a".into()),
        },
        WindowOp::Close,
        WindowOp::Destroy { logical_id: 4 },
        WindowOp::Rename {
            title: "Review".into(),
        },
        WindowOp::ResetTitle,
        WindowOp::FocusSpace {
            space: "child".into(),
            host: None,
        },
    ] {
        let encoded = serde_json::to_string(&op).unwrap();
        assert_eq!(serde_json::from_str::<WindowOp>(&encoded).unwrap(), op);
    }
    assert!(
        serde_json::from_str::<WindowOp>(r#"{"op":"open","logical_id":4,"runtime_id":7}"#).is_err()
    );
}
