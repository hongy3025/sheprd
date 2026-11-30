use super::super::{SessionRoute, SpaceKey};
use sheprd_session::Keeper;

#[test]
fn workspace_identity_includes_remote_session_and_backend() {
    let first = SpaceKey::new(
        SessionRoute::HerdrRemote {
            endpoint_id: "ssh:device".to_owned(),
            session: "one".to_owned(),
        },
        Keeper::Herdr1,
        "w1",
    )
    .unwrap();
    let second = SpaceKey::new(
        SessionRoute::HerdrRemote {
            endpoint_id: "ssh:device".to_owned(),
            session: "two".to_owned(),
        },
        Keeper::Herdr1,
        "w1",
    )
    .unwrap();
    let core = SpaceKey::new(
        SessionRoute::CoreRemote {
            endpoint_id: "ssh:device".to_owned(),
        },
        Keeper::App,
        "w1",
    )
    .unwrap();

    assert_ne!(first, second);
    assert_ne!(first, core);
}
