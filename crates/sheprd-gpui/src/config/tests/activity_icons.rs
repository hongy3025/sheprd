use super::*;
use crate::config::preferences::Preference;
use sheprd_control_protocol::ActivityPanel;

#[test]
fn activity_icons_default_to_visible_and_preserve_unknown_keys() -> anyhow::Result<()> {
    for config in [Config::default(), Config::parse(DEFAULT_CONFIG)?] {
        for &panel in ActivityPanel::ALL {
            assert!(
                config.sidebar_style.activity_icon_visible(panel),
                "{panel:?}"
            );
        }
    }
    let config = Config::parse(
        "[sidebar.icons]\nusage = false\nports = false\nsecurity = false\nissues = false\npull-requests = false\n",
    )?;
    for panel in [
        ActivityPanel::Usage,
        ActivityPanel::Ports,
        ActivityPanel::Security,
        ActivityPanel::Issues,
        ActivityPanel::PullRequests,
    ] {
        assert!(
            !config.sidebar_style.activity_icon_visible(panel),
            "{panel:?}"
        );
    }
    assert!(
        config
            .sidebar_style
            .activity_icon_visible(ActivityPanel::Workspaces)
    );
    assert!(
        config
            .sidebar_style
            .activity_icon_visible(ActivityPanel::Overview)
    );
    for (key, value) in [("usage", "\"off\""), ("workspaces", "false")] {
        assert!(
            Config::parse(&format!("[sidebar.icons]\n{key} = {value}\n")).is_err(),
            "{key} = {value}"
        );
    }
    assert_eq!(
        Config::parse("[sidebar.icons]\nfuture-icon = false\n")?.unknown_keys,
        ["sidebar.icons.future-icon"]
    );
    Ok(())
}

#[test]
fn saving_one_icon_preserves_other_icons_and_comments() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("local.toml");
    fs::write(
        &path,
        "[sidebar]\nfamily = 'Inter' # font\n[sidebar.icons]\nports = false # ports\nusage = true # usage\n",
    )?;
    for visible in [false, true] {
        Config::save_preference_path(
            Preference::SidebarActivityIcon {
                name: "usage",
                visible,
            },
            &path,
        )?;
        let text = fs::read_to_string(&path)?;
        assert!(text.contains("family = 'Inter' # font"), "{text}");
        assert!(text.contains("ports = false # ports"), "{text}");
        assert!(text.contains("# usage"), "{text}");
        let style = Config::parse(&text)?.sidebar_style;
        assert_eq!(style.activity_icon_visible(ActivityPanel::Usage), visible);
        assert!(!style.activity_icon_visible(ActivityPanel::Ports));
    }
    Ok(())
}

#[test]
fn nested_cli_settings_are_checked_and_do_not_clobber_other_values() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("config-gpui.toml");
    let local = path.with_extension("local.toml");
    let daemon = dir.path().join("absent.toml");
    fs::write(
        &local,
        "[sidebar.icons]\nports = false # keep\nfuture-icon = false # newer version\n",
    )?;
    assert!(Config::edit_key_at(
        &local,
        &daemon,
        "sidebar.icons.usage",
        Some(parse_value("false")),
    )?);
    assert_eq!(
        Config::effective_value_at(&path, "sidebar.icons.usage")?,
        Some((toml::Value::Boolean(false), Layer::Local))
    );
    let before = fs::read_to_string(&local)?;
    assert!(before.contains("ports = false # keep"), "{before}");
    assert!(
        before.contains("future-icon = false # newer version"),
        "{before}"
    );
    for key in ["sidebar.icons.usgae", "sidebar.icons.workspaces"] {
        assert!(Config::edit_key_at(&local, &daemon, key, Some(parse_value("false"))).is_err());
        assert_eq!(fs::read_to_string(&local)?, before);
    }
    assert!(Config::edit_key_at(
        &local,
        &daemon,
        "sidebar.icons.usage",
        None,
    )?);
    assert_eq!(
        Config::effective_value_at(&path, "sidebar.icons.usage")?,
        Some((toml::Value::Boolean(true), Layer::Default))
    );
    Ok(())
}
