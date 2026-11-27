use sheprd_session::Keeper;

/// A stable connection route, independent of a live connection or its state.
#[derive(
    Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum SessionRoute {
    HerdrLocal {
        client_socket: String,
    },
    HerdrRemote {
        endpoint_id: String,
        session: String,
    },
    CoreLocal {
        client_socket: String,
    },
    CoreRemote {
        endpoint_id: String,
    },
}

impl SessionRoute {
    pub(crate) fn is_valid(&self) -> bool {
        match self {
            Self::HerdrLocal { client_socket } | Self::CoreLocal { client_socket } => {
                !client_socket.is_empty()
            }
            Self::HerdrRemote {
                endpoint_id,
                session,
            } => !endpoint_id.is_empty() && !session.is_empty(),
            Self::CoreRemote { endpoint_id } => !endpoint_id.is_empty(),
        }
    }

    pub(crate) fn keeper(&self) -> Keeper {
        match self {
            Self::HerdrLocal { .. } | Self::HerdrRemote { .. } => Keeper::Herdr1,
            Self::CoreLocal { .. } | Self::CoreRemote { .. } => Keeper::App,
        }
    }

    pub(crate) fn for_endpoint(
        endpoint: &crate::endpoint::Endpoint,
        keeper: Keeper,
    ) -> Result<Self, super::Error> {
        let target = &endpoint.connection.target;
        match (keeper, target.is_remote()) {
            (Keeper::Herdr1, true) => {
                let session = target
                    .remote_session()
                    .ok_or(super::Error::MissingRemoteSession)?;
                Ok(Self::HerdrRemote {
                    endpoint_id: endpoint.id.clone(),
                    session: session.to_owned(),
                })
            }
            (Keeper::Herdr1, false) => {
                let path = target.socket_path().map_err(super::Error::LocalSocket)?;
                Ok(Self::HerdrLocal {
                    client_socket: path.to_string_lossy().into_owned(),
                })
            }
            (Keeper::App, true) => Ok(Self::CoreRemote {
                endpoint_id: endpoint.id.clone(),
            }),
            (Keeper::App, false) => {
                let path = target.socket_path().map_err(super::Error::LocalSocket)?;
                Ok(Self::CoreLocal {
                    client_socket: path.to_string_lossy().into_owned(),
                })
            }
        }
    }
}

/// A workspace identity is only unique within its backend and session route.
#[derive(
    Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub(crate) struct SpaceKey {
    pub(crate) route: SessionRoute,
    pub(crate) keeper: Keeper,
    pub(crate) workspace_id: String,
}

impl SpaceKey {
    pub(crate) fn is_valid(&self) -> bool {
        !self.workspace_id.is_empty() && self.route.keeper() == self.keeper && self.route.is_valid()
    }

    pub(crate) fn new(
        route: SessionRoute,
        keeper: Keeper,
        workspace_id: impl Into<String>,
    ) -> Result<Self, super::Error> {
        if route.keeper() != keeper {
            return Err(super::Error::KeeperMismatch);
        }
        let workspace_id = workspace_id.into();
        if workspace_id.is_empty() {
            return Err(super::Error::EmptyWorkspaceId);
        }
        Ok(Self {
            route,
            keeper,
            workspace_id,
        })
    }
}
