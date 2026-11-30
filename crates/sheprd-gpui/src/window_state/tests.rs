mod limits;
mod migration;
mod ownership;
mod startup;

use super::*;
use serde_json::{Value, json};

pub(super) fn geometry(x: f32) -> Geometry {
    Geometry {
        x,
        y: 50.,
        width: 900.,
        height: 700.,
        display: None,
    }
}

pub(super) fn route() -> Value {
    json!({
        "kind": "herdr_local",
        "client_socket": "/tmp/sheprd-test.sock"
    })
}

pub(super) fn space(workspace_id: &str) -> Value {
    json!({
        "route": route(),
        "keeper": "herdr1",
        "workspace_id": workspace_id
    })
}

pub(super) fn owner(space: Value, window: u64) -> Value {
    json!({
        "space": space,
        "window": window
    })
}

pub(super) fn window(
    id: u64,
    main: bool,
    open: bool,
    route: Option<Value>,
    selected: Option<Value>,
    geometry: Option<Geometry>,
) -> Value {
    json!({
        "record": {
            "id": id,
            "main": main,
            "open": open,
            "routes": route.into_iter().collect::<Vec<_>>(),
            "selected": selected,
            "custom_title": null
        },
        "geometry": geometry
    })
}

pub(super) fn saved_state(windows: Vec<Value>, owners: Vec<Value>, next_id: u64) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "version": 2,
        "next_id": next_id,
        "windows": windows,
        "owners": owners
    }))
    .unwrap()
}
