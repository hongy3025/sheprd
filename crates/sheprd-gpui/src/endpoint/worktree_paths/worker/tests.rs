#![allow(clippy::unwrap_used)]

use super::*;

impl Background {
    pub(in crate::endpoint) fn ready(response: serde_json::Value) -> Self {
        let (sender, result) = mpsc::sync_channel(1);
        let _ = sender.send(Ok(response));
        Self {
            result,
            stop: Arc::new(AtomicBool::new(false)),
        }
    }
}

#[test]
fn a_busy_daemon_is_retried_without_retrying_other_errors() {
    let stop = AtomicBool::new(false);
    let mut attempts = 0;
    let response = retry_busy(
        &stop,
        || {
            attempts += 1;
            if attempts <= 2 {
                Err(Error::Api(api::Error::Remote(serde_json::json!({
                    "code": "worktree_busy"
                }))))
            } else {
                Ok(serde_json::json!({"result": "ready"}))
            }
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(response["result"], "ready");
    assert_eq!(attempts, 3);

    attempts = 0;
    let failed = retry_busy(
        &stop,
        || {
            attempts += 1;
            Err(Error::Api(api::Error::Remote(serde_json::json!({
                "code": "permission_denied"
            }))))
        },
        |_| panic!("a permanent error must not be retried"),
    );
    assert!(matches!(failed, Err(Error::Api(api::Error::Remote(_)))));
    assert_eq!(attempts, 1);
}

#[test]
fn cancellation_prevents_a_busy_request_from_being_retried() {
    let stop = AtomicBool::new(false);
    let mut attempts = 0;
    let result = retry_busy(
        &stop,
        || {
            attempts += 1;
            Err(Error::Api(api::Error::Remote(serde_json::json!({
                "code": "worktree_busy"
            }))))
        },
        |_| stop.store(true, Ordering::Release),
    );
    assert!(matches!(result, Err(Error::Api(api::Error::Remote(_)))));
    assert_eq!(attempts, 1);
}
