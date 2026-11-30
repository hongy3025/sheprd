use crate::{
    browser::{
        Scope,
        view::{scope, workspace_scope},
    },
    endpoint::Endpoint,
    window_ownership::{SessionRoute, SpaceKey},
};
use sheprd_client::ConnectTarget;
use sheprd_session::Keeper;
use std::path::PathBuf;

fn remote_endpoint(session: &str) -> Endpoint {
    Endpoint::new(
        "ssh:device".to_owned(),
        "Device".to_owned(),
        ConnectTarget::Ssh {
            target: "user@host".to_owned(),
            session: session.to_owned(),
        },
        true,
    )
}

#[test]
fn remote_browser_scopes_distinguish_sessions_and_keepers_of_one_host() {
    let first = remote_endpoint("one");
    let second = remote_endpoint("two");

    let first_scope = workspace_scope(&first, Keeper::Herdr1).unwrap();
    let second_scope = workspace_scope(&second, Keeper::Herdr1).unwrap();
    let core_scope = workspace_scope(&second, Keeper::App).unwrap();

    assert_ne!(first_scope, second_scope);
    assert_ne!(second_scope, core_scope);
    assert_eq!(
        first_scope,
        workspace_scope(&remote_endpoint("one"), Keeper::Herdr1).unwrap()
    );
    assert_eq!(first_scope.as_str(), "ssh:device");
    assert_eq!(scope(&first).as_str(), "ssh:device");
}

#[test]
fn browser_scope_migrates_only_a_unique_legacy_workspace_identity() {
    let route = SessionRoute::HerdrRemote {
        endpoint_id: "ssh:device".to_owned(),
        session: "one".to_owned(),
    };
    let first = SpaceKey::new(route, Keeper::Herdr1, "w1").unwrap();
    let legacy = Scope::endpoint("ssh:device");

    assert_eq!(
        Scope::migrate_legacy(&legacy, "w1", &[first.clone()]),
        Some(workspace_scope(&remote_endpoint("one"), Keeper::Herdr1).unwrap())
    );

    let second = SpaceKey::new(
        SessionRoute::HerdrRemote {
            endpoint_id: "ssh:device".to_owned(),
            session: "two".to_owned(),
        },
        Keeper::Herdr1,
        "w1",
    )
    .unwrap();
    assert_eq!(Scope::migrate_legacy(&legacy, "w1", &[first, second]), None);
    let second_scope = workspace_scope(&remote_endpoint("two"), Keeper::Herdr1).unwrap();
    let serialized = serde_json::to_string(&second_scope).unwrap();
    assert_eq!(
        serde_json::from_str::<Scope>(&serialized).unwrap(),
        second_scope
    );
    assert_eq!(
        serde_json::from_str::<Scope>("\"ssh:device\"").unwrap(),
        Scope::endpoint("ssh:device")
    );
}

#[test]
fn local_browser_scope_uses_the_resolved_socket_and_migrates_legacy_values() {
    let first = Endpoint::new(
        "socket:one".to_owned(),
        "One".to_owned(),
        ConnectTarget::Socket(PathBuf::from("/run/herdr.sock")),
        true,
    );
    let second = Endpoint::new(
        "socket:two".to_owned(),
        "Two".to_owned(),
        ConnectTarget::Socket(PathBuf::from("/run/herdr.sock")),
        true,
    );
    let scope = workspace_scope(&first, Keeper::Herdr1).unwrap();
    let key = SpaceKey::new(
        SessionRoute::HerdrLocal {
            client_socket: "/run/herdr.sock".to_owned(),
        },
        Keeper::Herdr1,
        "w1",
    )
    .unwrap();

    assert_eq!(scope, workspace_scope(&second, Keeper::Herdr1).unwrap());
    assert_eq!(scope.as_str(), "local:/run/herdr.sock");
    assert_eq!(
        Scope::migrate_legacy(
            &Scope::local(PathBuf::from("/run/herdr.sock").as_path()),
            "w1",
            &[key]
        ),
        Some(scope.clone())
    );

    let core_scope = crate::browser::core_scope(&first);
    let core_key = SpaceKey::new(
        SessionRoute::CoreLocal {
            client_socket: "/run/herdr.sock".to_owned(),
        },
        Keeper::App,
        "core-w1",
    )
    .unwrap();
    assert_ne!(scope, core_scope);
    assert_eq!(
        Scope::migrate_legacy(
            &Scope::local(PathBuf::from("/run/herdr.sock").as_path()),
            "core-w1",
            &[core_key],
        ),
        Some(core_scope)
    );
}
