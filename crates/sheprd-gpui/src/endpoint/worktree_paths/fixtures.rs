use super::{Directory, WorktreePaths};

impl WorktreePaths {
    pub(in crate::endpoint) fn seed_directory_for_test(&mut self, workspace_id: &str, path: &str) {
        self.directories.insert(
            workspace_id.to_owned(),
            Directory {
                repo_key: String::new(),
                path: path.to_owned(),
            },
        );
    }
}
