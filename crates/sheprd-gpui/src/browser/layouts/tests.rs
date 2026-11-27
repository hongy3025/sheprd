#![allow(clippy::unwrap_used)]
use super::*;

mod scope_migration;

#[test]
fn saved_layouts_round_trip_and_damaged_files_are_refused() {
    let layout = r#"{"groups":[{"pick":null,"share":0.5},{"pick":{"kind":"page","id":3},"share":0.5}],"active":1}"#;
    let file = format!(
        r#"{{"layouts":[{{"scope":"local:/x.sock","workspace":"w1","layout":{layout}}}]}}"#
    );
    let parsed = parse(file.as_bytes()).unwrap();
    let key = (Scope::local("/x.sock".as_ref()), "w1".to_owned());
    let saved = parsed.get(&key).unwrap();
    assert_eq!(serde_json::to_string(saved).unwrap(), layout);
    let bytes = serde_json::to_vec(&Saved {
        layouts: vec![Entry {
            scope: key.0.clone(),
            workspace: key.1.clone(),
            layout: saved.clone(),
        }],
    })
    .unwrap();
    assert_eq!(parse(&bytes).unwrap(), parsed);
    for invalid in [
        r#"{"layouts":[{"scope":"s","workspace":"","layout":{"groups":[{"pick":null,"share":1}],"active":0}}]}"#,
        r#"{"layouts":[{"scope":"s","workspace":"w","layout":{"groups":[],"active":0}}]}"#,
        r#"{"layouts":[{"scope":"s","workspace":"w","layout":{"groups":[{"pick":{"kind":"file","id":"x"},"share":1}],"active":0}}]}"#,
        r#"{"layouts":"#,
    ] {
        assert!(parse(invalid.as_bytes()).is_err(), "{invalid}");
    }
}

#[gpui::test]
fn records_write_changes_only_and_closed_workspaces_are_forgotten(cx: &mut gpui::TestAppContext) {
    let layout: SavedLayout =
        serde_json::from_str(r#"{"groups":[{"pick":null,"share":1}],"active":0}"#).unwrap();
    let scope = Scope::endpoint("local");
    let (one, two) = (
        (scope.clone(), "w1".to_owned()),
        (Scope::endpoint("ssh:box"), "w1".to_owned()),
    );
    cx.update(|cx| {
        // Forgetting what was never saved claims nothing.
        Layouts::record(cx, &one, None);
        assert!(!cx.has_global::<Layouts>());
        Layouts::record(cx, &one, Some(layout.clone()));
        Layouts::record(cx, &two, Some(layout.clone()));
        assert_eq!(Layouts::snapshot(cx).len(), 2);
        Layouts::forget_workspaces(cx, &scope, &["w1".to_owned()]);
        let left = Layouts::snapshot(cx);
        assert!(!left.contains_key(&one) && left.contains_key(&two));
        Layouts::record(cx, &two, None);
        assert!(Layouts::snapshot(cx).is_empty());
    });
}
