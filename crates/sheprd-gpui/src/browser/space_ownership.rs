use super::Scope;

impl super::Browser {
    /// Drops window-local state for a Space whose owner changed.
    pub(crate) fn forget_space_layout(&mut self, key: &(Scope, String)) {
        self.layouts.remove(key);
        self.saved.remove(key);
        if self.restored.as_ref() == Some(key) {
            self.restored = None;
        }
        if self
            .new_tab_group
            .as_ref()
            .is_some_and(|(workspace, _)| workspace == key)
        {
            self.new_tab_group = None;
        }
    }
}
