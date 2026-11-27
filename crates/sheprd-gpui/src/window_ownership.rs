mod directory;
mod error;
mod hierarchy;
mod identity;

#[cfg(test)]
mod tests;

pub(crate) use directory::{
    LogicalWindowId, MAX_CUSTOM_TITLE_BYTES, MAX_WINDOWS, WindowDirectory, WindowRecord,
    clean_title,
};
pub(crate) use error::Error;
pub(crate) use hierarchy::SpaceGroup;
pub(crate) use identity::{SessionRoute, SpaceKey};
