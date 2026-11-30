use super::*;

#[test]
fn logical_window_actions_have_simplified_chinese_translations() {
    let locale: Locale = "zh-Hans".parse().unwrap();
    show(&locale);

    assert_eq!(fl!("window-rename-title"), "重命名窗口");
    assert_eq!(fl!("window-rename-save"), "保存");
    assert_eq!(fl!("window-destroy-title"), "销毁窗口");
    assert_eq!(fl!("window-destroy-confirm"), "销毁");
}
