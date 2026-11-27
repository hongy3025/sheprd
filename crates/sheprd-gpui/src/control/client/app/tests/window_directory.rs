use super::*;
use crate::control::protocol::app::WindowDirectoryEntry;

#[test]
fn window_list_text_distinguishes_logical_and_runtime_ids() {
    let mut text = String::new();
    describe_window_entry(
        &WindowDirectoryEntry {
            logical_id: 4,
            runtime_id: Some(22),
            main: false,
            open: true,
            title: "Review queue".into(),
        },
        &mut text,
    );
    describe_window_entry(
        &WindowDirectoryEntry {
            logical_id: 9,
            runtime_id: None,
            main: false,
            open: false,
            title: "Kept window".into(),
        },
        &mut text,
    );
    assert_eq!(
        text,
        " 4 Review queue (open, runtime 22)\n 9 Kept window (closed)\n"
    );
}
