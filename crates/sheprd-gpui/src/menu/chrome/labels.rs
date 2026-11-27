use crate::i18n::fl;

/// What the menu shows for `item`, one of [`SheprdWindow::menu_items`]' keys,
/// which stay English as its selectors and dispatch do.
pub(super) fn menu_item_label(item: &str) -> String {
    match item {
        "settings" => fl!("menu-chrome-settings"),
        "shortcuts" => fl!("menu-chrome-shortcuts"),
        "themes" => fl!("menu-chrome-themes"),
        "increase font size" => fl!("menu-chrome-increase-font-size"), // i18n: data
        "decrease font size" => fl!("menu-chrome-decrease-font-size"), // i18n: data
        "reset font size" => fl!("menu-chrome-reset-font-size"),       // i18n: data
        "command palette" => fl!("menu-chrome-command-palette"),       // i18n: data
        "workspaces" => fl!("menu-chrome-workspaces"),
        "reload GUI config" => fl!("menu-chrome-reload-gui-config"), // i18n: data
        "app updates" => fl!("menu-chrome-app-updates"),             // i18n: data
        "preview app update" => fl!("menu-chrome-preview-app-update"), // i18n: data
        "GitHub sign-in" => fl!("menu-chrome-github-sign-in"),       // i18n: data
        "about" => fl!("menu-chrome-about"),
        "reload daemon config" => fl!("menu-chrome-reload-daemon-config"), // i18n: data
        "update ready" => fl!("menu-chrome-update-ready"),                 // i18n: data
        "what's new" => fl!("menu-chrome-whats-new"),                      // i18n: data
        "detach" => fl!("menu-chrome-detach"),
        "reconnect" => fl!("menu-chrome-reconnect"),
        item => item.to_owned(),
    }
}
