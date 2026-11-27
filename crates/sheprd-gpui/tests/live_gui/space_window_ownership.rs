pub(super) fn verify(log: &str) {
    assert!(
        log.contains("GUI space window ownership verified: empty_new_window=true group_owner=true"),
        "the native GUI did not verify empty-window ownership transfer"
    );
    #[cfg(not(target_os = "macos"))]
    assert!(
        log.contains(
            "GUI logical window reopen verified: closed_record_preserved=true same_logical_id=true reopened=true"
        ),
        "the native GUI did not verify Closed-window restoration"
    );
}
