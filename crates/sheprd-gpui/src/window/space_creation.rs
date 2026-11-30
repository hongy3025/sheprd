use crate::{
    i18n::{Localize, fl},
    window_ownership::{LogicalWindowId, SessionRoute, SpaceKey},
    window_state::WindowState,
};
use gpui::Context;
use sheprd_client::Method;
use sheprd_session::Keeper;

#[derive(Clone, Debug)]
pub(crate) struct PendingSpaceCreation {
    pub(crate) boot_id: String,
    pub(crate) endpoint_id: String,
    pub(crate) owner: Option<LogicalWindowId>,
    pub(crate) request_id: String,
}

impl super::SheprdWindow {
    pub(crate) fn request_space_creation(
        &mut self,
        boot_id: &str,
        method: Method,
        params: serde_json::Value,
    ) -> crate::Result<String> {
        if self.pending_space_creation.is_some() {
            return Err(crate::Error::ConnectionBusy);
        }
        let endpoint = &self.endpoints[self.selected_endpoint];
        let request_id = endpoint
            .connection
            .request_workspace_creation(boot_id, method, params)?;
        self.pending_space_creation = Some(PendingSpaceCreation {
            boot_id: boot_id.to_owned(),
            endpoint_id: endpoint.id.clone(),
            owner: self.logical_window_id,
            request_id: request_id.clone(),
        });
        Ok(request_id)
    }

    #[track_caller]
    pub(crate) fn request_space_creation_focus_change(
        &mut self,
        label: &str,
        method: Method,
        params: serde_json::Value,
    ) -> bool {
        let Some(snapshot) = self.live.snapshot.as_ref() else {
            return false;
        };
        let boot_id = snapshot.boot_id.clone();
        match self.request_space_creation(&boot_id, method, params) {
            Ok(_) => {
                #[cfg(feature = "integration-test")]
                self.navigations
                    .record(label, None, std::panic::Location::caller());
                self.fence_focus_change(None);
                true
            }
            Err(error) => {
                self.local_error = Some(fl!(
                    "window-notices-request-failed",
                    operation = label,
                    error = error.localize()
                ));
                false
            }
        }
    }

    pub(crate) fn update_pending_space_creation(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_space_creation.clone() else {
            return;
        };
        let Some(index) = self
            .endpoints
            .iter()
            .position(|endpoint| endpoint.id == pending.endpoint_id)
        else {
            self.pending_space_creation = None;
            return;
        };
        let current = {
            let live = if index == self.selected_endpoint {
                &self.live
            } else {
                &self.endpoints[index].live
            };
            live.status.is_connected()
                && live
                    .snapshot
                    .as_ref()
                    .is_some_and(|snapshot| snapshot.boot_id == pending.boot_id)
        };
        if !current {
            self.endpoints[index]
                .connection
                .retire_answer(crate::state::Answer::WorkspaceCreation, &pending.request_id);
            self.pending_space_creation = None;
            return;
        }
        let result = {
            let live = if index == self.selected_endpoint {
                &self.live
            } else {
                &self.endpoints[index].live
            };
            live.workspace_creation_response
                .as_ref()
                .filter(|(id, _)| id == &pending.request_id)
                .and_then(|(_, result)| result.clone())
        };
        let Some(result) = result else {
            return;
        };
        self.endpoints[index]
            .connection
            .retire_answer(crate::state::Answer::WorkspaceCreation, &pending.request_id);
        self.pending_space_creation = None;
        match result {
            Ok(response) => {
                if let Some(error) = response.get("error").filter(|error| !error.is_null()) {
                    self.local_error =
                        Some(crate::daemon::Error::Response(error.clone()).localize());
                } else if let Some(workspace_id) = created_workspace_id(&response) {
                    if let Some(owner) = pending.owner {
                        self.claim_created_space_for(
                            owner,
                            index,
                            Keeper::Herdr1,
                            &workspace_id,
                            cx,
                        );
                    }
                } else {
                    self.local_error = Some(fl!("workspace-dialog-unexpected"));
                }
            }
            Err(error) => self.local_error = Some(error.to_string()),
        }
        cx.notify();
    }

    pub(crate) fn claim_created_space(
        &mut self,
        endpoint_index: usize,
        keeper: Keeper,
        workspace_id: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(owner) = self.logical_window_id else {
            return;
        };
        self.claim_created_space_for(owner, endpoint_index, keeper, workspace_id, cx);
    }

    fn claim_created_space_for(
        &mut self,
        owner: LogicalWindowId,
        endpoint_index: usize,
        keeper: Keeper,
        workspace_id: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(endpoint) = self.endpoints.get(endpoint_index) else {
            return;
        };
        let route = match SessionRoute::for_endpoint(endpoint, keeper) {
            Ok(route) => route,
            Err(error) => {
                self.local_error = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        let key = match SpaceKey::new(route, keeper, workspace_id) {
            Ok(key) => key,
            Err(error) => {
                self.local_error = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        if !cx.has_global::<WindowState>() {
            return;
        }
        let result = cx
            .global_mut::<WindowState>()
            .claim_created_space(owner, &key);
        match result {
            Ok(true) => {
                self.refresh_space_ownership(cx);
                cx.notify();
            }
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(%error, "Could not assign a created Space to its window");
                self.local_error = Some(error.to_string());
                cx.notify();
            }
        }
    }
}

fn created_workspace_id(response: &serde_json::Value) -> Option<String> {
    let result = &response["result"];
    (result["type"] == "workspace_created")
        .then(|| result["workspace"]["workspace_id"].as_str())
        .flatten()
        .filter(|id| !id.is_empty() && id.len() <= 8192 && !id.chars().any(char::is_control))
        .map(str::to_owned)
}
