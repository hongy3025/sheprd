use crate::window_ownership::{SessionRoute, SpaceKey};
use serde::{Deserialize, Serialize};

/// A browser's workspace identity. Legacy host-only values remain isolated
/// until the complete logical-window route set can resolve them unambiguously.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Scope {
    identity: ScopeIdentity,
    host: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum ScopeIdentity {
    Legacy(String),
    Space {
        route: SessionRoute,
        keeper: sheprd_session::Keeper,
    },
}

const SPACE_SCOPE_PREFIX: &str = "sheprd-space:v1:";

impl Scope {
    /// A legacy local host, named by its client socket.
    pub(crate) fn local(client_socket: &std::path::Path) -> Self {
        let host = format!("local:{}", client_socket.display());
        Self {
            identity: ScopeIdentity::Legacy(host.clone()),
            host,
        }
    }

    /// A Space's browser state, qualified by route and backend.
    pub(crate) fn for_space(route: SessionRoute, keeper: sheprd_session::Keeper) -> Self {
        let host = match &route {
            SessionRoute::HerdrLocal { client_socket } => format!("local:{client_socket}"),
            SessionRoute::HerdrRemote { endpoint_id, .. }
            | SessionRoute::CoreRemote { endpoint_id } => endpoint_id.clone(),
            SessionRoute::CoreLocal { client_socket } => format!("local:{client_socket}"),
        };
        Self {
            identity: ScopeIdentity::Space { route, keeper },
            host,
        }
    }

    /// A legacy host-only value, kept readable for old tab and layout files.
    pub(crate) fn endpoint(id: &str) -> Self {
        Self {
            identity: ScopeIdentity::Legacy(id.to_owned()),
            host: id.to_owned(),
        }
    }

    /// Whether the host this Space belongs to is local.
    pub(crate) fn is_local(&self) -> bool {
        self.host.starts_with("local:")
    }

    /// The backend for a route-qualified Space; legacy values are unresolved.
    pub(crate) fn keeper(&self) -> Option<sheprd_session::Keeper> {
        match &self.identity {
            ScopeIdentity::Legacy(_) => None,
            ScopeIdentity::Space { keeper, .. } => Some(*keeper),
        }
    }

    /// The host-only identity used by per-host core and code-server state.
    pub(crate) fn host_scope(&self) -> Self {
        match &self.identity {
            ScopeIdentity::Legacy(_) => self.clone(),
            ScopeIdentity::Space { route, .. } => match route {
                SessionRoute::HerdrLocal { client_socket }
                | SessionRoute::CoreLocal { client_socket } => {
                    Self::local(std::path::Path::new(client_socket))
                }
                SessionRoute::HerdrRemote { endpoint_id, .. }
                | SessionRoute::CoreRemote { endpoint_id } => Self::endpoint(endpoint_id),
            },
        }
    }

    /// Whether this scope names the same host as a host-level scope.
    pub(crate) fn same_host(&self, other: &Self) -> bool {
        self.host == other.host
    }

    /// Resolves a legacy entry only if its workspace ID has one route/backend
    /// owner on the host named by the old value.
    pub(crate) fn migrate_legacy(
        legacy: &Self,
        workspace_id: &str,
        spaces: &[SpaceKey],
    ) -> Option<Self> {
        if !matches!(&legacy.identity, ScopeIdentity::Legacy(_)) {
            return None;
        }
        let mut resolved = None;
        for space in spaces
            .iter()
            .filter(|space| space.workspace_id == workspace_id)
        {
            let scope = Self::for_space(space.route.clone(), space.keeper);
            if !scope.same_host(legacy) {
                continue;
            }
            if resolved.as_ref().is_some_and(|previous| previous != &scope) {
                return None;
            }
            resolved = Some(scope);
        }
        resolved
    }

    /// The host identity as `tab list` reports it.
    pub(crate) fn as_str(&self) -> &str {
        &self.host
    }
}

impl Serialize for Scope {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match &self.identity {
            ScopeIdentity::Legacy(value) => serializer.serialize_str(value),
            ScopeIdentity::Space { route, keeper } => {
                let encoded =
                    serde_json::to_string(&(route, keeper)).map_err(serde::ser::Error::custom)?;
                serializer.serialize_str(&format!("{SPACE_SCOPE_PREFIX}{encoded}"))
            }
        }
    }
}

impl<'de> Deserialize<'de> for Scope {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        let Some(encoded) = value.strip_prefix(SPACE_SCOPE_PREFIX) else {
            return Ok(Self::endpoint(&value));
        };
        let (route, keeper): (SessionRoute, sheprd_session::Keeper) =
            serde_json::from_str(encoded).map_err(serde::de::Error::custom)?;
        if route.keeper() != keeper {
            return Err(serde::de::Error::custom(
                "route and workspace backend do not match",
            ));
        }
        Ok(Self::for_space(route, keeper))
    }
}
