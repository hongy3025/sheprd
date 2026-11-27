use gpui::{Context, Div};

impl crate::SheprdWindow {
    pub(in crate::menu) fn optional_dialog_page(&self, cx: &mut Context<Self>) -> Option<Div> {
        self.cloud_batch_page(cx)
            .or_else(|| self.window_dialog_page(cx))
    }
}
