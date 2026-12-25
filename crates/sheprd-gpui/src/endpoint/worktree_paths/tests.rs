#![allow(clippy::unwrap_used)]

use super::*;

impl WorktreePaths {
    fn begin_lookup(&mut self, request: &str, boot: &str, repo_key: &str, workspace_ids: &[&str]) {
        let lookup = Lookup::new(
            repo_key.to_owned(),
            workspace_ids.iter().map(|id| (*id).to_owned()).collect(),
            serde_json::Value::Null,
        );
        self.reconcile(boot, vec![lookup]);
        assert!(self.begin_next(request.to_owned()));
    }
}

#[test]
fn completed_lookup_caches_only_paths_for_current_open_workspaces() {
    let mut paths = WorktreePaths::default();
    paths.begin_lookup("request-1", "boot-1", "repo-key", &["w4", "w5"]);
    assert!(paths.complete_lookup(
        "request-1",
        vec![
            ("w4".to_owned(), "/repo/worktrees/fix-sidebar".to_owned()),
            ("other".to_owned(), "/repo/worktrees/not-open".to_owned()),
        ],
    ));
    assert_eq!(paths.directory("w4"), Some("/repo/worktrees/fix-sidebar"));
    assert_eq!(paths.directory("other"), None);
}

#[test]
fn lookup_rejects_old_boot_and_changed_workspace_membership() {
    let mut old_boot = WorktreePaths::default();
    old_boot.begin_lookup("request-1", "boot-1", "repo-key", &["w4"]);
    old_boot.reconcile(
        "boot-2",
        vec![Lookup::new(
            "repo-key".into(),
            vec!["w4".into()],
            serde_json::Value::Null,
        )],
    );
    assert!(!old_boot.complete_lookup(
        "request-1",
        vec![("w4".to_owned(), "/repo/worktrees/fix-sidebar".to_owned())],
    ));
    assert_eq!(old_boot.directory("w4"), None);
    assert!(
        old_boot.next_lookup().is_some(),
        "an old boot must not block the new request"
    );

    let mut changed_membership = WorktreePaths::default();
    changed_membership.begin_lookup("request-2", "boot-1", "repo-key", &["w4"]);
    changed_membership.reconcile(
        "boot-1",
        vec![Lookup::new(
            "repo-key".into(),
            vec!["w4".into(), "w5".into()],
            serde_json::Value::Null,
        )],
    );
    assert!(!changed_membership.complete_lookup(
        "request-2",
        vec![("w4".to_owned(), "/repo/worktrees/fix-sidebar".to_owned())],
    ));
    assert_eq!(changed_membership.directory("w4"), None);
    assert!(changed_membership.next_lookup().is_some());
}

#[test]
fn queued_lookups_are_serial_and_failed_membership_is_not_retried() {
    let mut paths = WorktreePaths::default();
    let lookups = || {
        vec![
            Lookup::new("repo-z".into(), vec!["wz".into()], serde_json::Value::Null),
            Lookup::new("repo-a".into(), vec!["wa".into()], serde_json::Value::Null),
        ]
    };
    paths.reconcile("boot-1", lookups());
    assert_eq!(paths.next_lookup().unwrap().repo_key, "repo-a");
    assert!(paths.begin_next("request-a".into()));
    assert!(paths.next_lookup().is_none());
    paths.fail_lookup("request-a");
    assert_eq!(paths.next_lookup().unwrap().repo_key, "repo-z");
    assert!(paths.begin_next("request-z".into()));
    paths.fail_lookup("request-z");
    paths.reconcile("boot-1", lookups());
    assert!(paths.next_lookup().is_none());
}

#[test]
fn collapsing_a_group_drops_its_queued_lookup_and_cached_path() {
    let lookup = || {
        Lookup::new(
            "repo-key".into(),
            vec!["w4".into()],
            serde_json::Value::Null,
        )
    };
    let mut paths = WorktreePaths::default();
    paths.reconcile("boot-1", vec![lookup()]);
    paths.begin_next("request-1".into());
    assert!(paths.complete_lookup(
        "request-1",
        vec![("w4".to_owned(), "/repo/worktrees/fix-sidebar".to_owned())],
    ));
    paths.reconcile("boot-1", vec![]);
    assert_eq!(paths.directory("w4"), None);
    assert!(paths.next_lookup().is_none());
}

#[test]
fn reopening_a_group_rejects_its_pre_collapse_response() {
    let lookup = || {
        Lookup::new(
            "repo-key".into(),
            vec!["w4".into()],
            serde_json::Value::Null,
        )
    };
    let mut paths = WorktreePaths::default();
    paths.begin_lookup("old", "boot-1", "repo-key", &["w4"]);
    paths.reconcile("boot-1", vec![]);
    assert!(paths.needs_lookup("boot-1", "repo-key", &["w4".into()]));
    paths.reconcile("boot-1", vec![lookup()]);
    assert!(!paths.complete_lookup("old", vec![("w4".into(), "/repo/old".into())]));
    assert_eq!(paths.directory("w4"), None);
    assert!(paths.begin_next("new".into()));
    assert!(paths.complete_lookup("new", vec![("w4".into(), "/repo/new".into())]));
    assert_eq!(paths.directory("w4"), Some("/repo/new"));
}

#[test]
fn a_workspace_moving_to_another_repository_does_not_keep_its_old_directory() {
    let mut paths = WorktreePaths::default();
    paths.begin_lookup("old", "boot-1", "repo-a", &["w4"]);
    assert!(paths.complete_lookup("old", vec![("w4".into(), "/repo-a/child".into())]));
    assert!(paths.needs_lookup("boot-1", "repo-b", &["w4".into()]));
    paths.reconcile(
        "boot-1",
        vec![Lookup::new(
            "repo-b".into(),
            vec!["w4".into()],
            serde_json::Value::Null,
        )],
    );
    assert_eq!(paths.directory("w4"), None);
    assert!(paths.begin_next("new".into()));
    assert!(paths.complete_lookup("new", vec![("w4".into(), "/repo-b/child".into())]));
    assert_eq!(paths.directory("w4"), Some("/repo-b/child"));
}

#[test]
fn a_failed_background_lookup_waits_for_surface_activation_before_retrying() {
    let mut paths = WorktreePaths::default();
    paths.begin_lookup("background", "boot-1", "repo-key", &["w4"]);
    paths.defer_lookup("background");
    assert!(paths.next_lookup().is_none());
    paths.activate_fallbacks();
    assert_eq!(paths.next_lookup().unwrap().repo_key, "repo-key");
    assert!(paths.begin_next("surface".into()));
    assert!(paths.complete_lookup("surface", vec![("w4".into(), "/repo/child".into())]));
    assert_eq!(paths.directory("w4"), Some("/repo/child"));
}

#[test]
fn a_surface_request_overtaken_by_deactivation_can_retry_in_background() {
    let mut paths = WorktreePaths::default();
    paths.begin_lookup("surface", "boot-1", "repo-key", &["w4"]);
    paths.retry_lookup("surface");
    assert_eq!(paths.next_lookup().unwrap().repo_key, "repo-key");
    assert!(paths.begin_next("background".into()));
    assert!(paths.complete_lookup("background", vec![("w4".into(), "/repo/child".into())]));
    assert_eq!(paths.directory("w4"), Some("/repo/child"));
}

#[test]
fn a_response_from_another_repository_is_not_accepted() {
    let mut paths = WorktreePaths::default();
    paths.begin_lookup("background", "boot-1", "repo-key", &["w4"]);
    let wrong = serde_json::json!({"result": {"source": {"repo_key": "other"}}});
    let right = serde_json::json!({"result": {"source": {"repo_key": "repo-key"}}});
    assert!(!paths.matches_repository("background", &wrong));
    assert!(paths.matches_repository("background", &right));
}
