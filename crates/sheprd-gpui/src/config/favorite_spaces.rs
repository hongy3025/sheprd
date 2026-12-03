//! The folders the Favorites menu opens new workspaces in. Each window sends
//! the folder it adds, not its whole list, so a window whose list is stale
//! cannot erase what another window added.
use super::{Config, Error, LOCAL_CONFIG, files::write_config};
use crate::Result;
use std::{fs, io::ErrorKind, path::Path};

const KEY: &str = "favorite_spaces";

/// Appends every folder not listed yet, in order, skipping blanks.
pub(crate) fn apply(folders: &mut Vec<String>, additions: &[String]) {
    for addition in additions {
        let folder = addition.trim();
        if folder.is_empty() || folders.iter().any(|known| known == folder) {
            continue;
        }
        folders.push(folder.to_owned());
    }
}

impl Config {
    /// Adds `additions` to the folders the local file holds now, under the
    /// config lock, and returns the list it holds afterwards.
    pub(crate) fn save_favorite_spaces(additions: &[String]) -> Result<Vec<String>> {
        let (_lock, local) = Self::prepare_files(&Self::path()?)?;
        Self::save_favorite_spaces_path(additions, &local)
    }

    pub(super) fn save_favorite_spaces_path(
        additions: &[String],
        path: &Path,
    ) -> Result<Vec<String>> {
        let result = (|| -> Result<Vec<String>> {
            let text = match fs::read_to_string(path) {
                Ok(text) => text,
                Err(error) if error.kind() == ErrorKind::NotFound => LOCAL_CONFIG.into(),
                Err(error) => return Err(error.into()),
            };
            let mut document = text.parse::<toml_edit::DocumentMut>()?;
            let mut folders = Vec::new();
            if let Some(item) = document.get(KEY) {
                for value in item.as_array().ok_or(Error::InvalidFavoriteSpaces)? {
                    let folder = value.as_str().ok_or(Error::InvalidFavoriteSpaces)?;
                    if !folders.iter().any(|known| known == folder) {
                        folders.push(folder.to_owned());
                    }
                }
            }
            apply(&mut folders, additions);
            if folders.is_empty() {
                document.remove(KEY);
            } else {
                let mut value =
                    toml_edit::Value::Array(folders.iter().map(String::as_str).collect());
                // A comment on the old list stays with the new one.
                if let Some(previous) = document.get(KEY).and_then(toml_edit::Item::as_value) {
                    *value.decor_mut() = previous.decor().clone();
                }
                document[KEY] = toml_edit::Item::Value(value);
            }
            write_config(path, &document.to_string())?;
            Ok(folders)
        })();
        result.map_err(|error| error.at_path(path))
    }
}
