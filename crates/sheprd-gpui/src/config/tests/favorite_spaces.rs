use super::*;

#[test]
fn favorite_spaces_load_once_each_without_blanks() -> anyhow::Result<()> {
    assert!(Config::parse("")?.favorite_spaces.is_empty());
    let config = Config::parse("favorite_spaces = ['/src/api', ' /src/web ', '/src/api', '']\n")?;
    assert_eq!(config.favorite_spaces, ["/src/api", " /src/web "]);
    assert!(config.unknown_keys.is_empty());
    assert!(Config::parse("favorite_spaces = '/src/api'\n").is_err());
    Ok(())
}

/// Favorites apply to the list the file holds when they are written, so a
/// folder another window added meanwhile stays, and duplicates are not added.
#[test]
fn favorites_apply_to_the_files_latest_list() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("local.toml");
    fs::write(
        &path,
        "# keep\ntheme = 'Nord' # mine\nfavorite_spaces = ['/src/api', '/src/api'] # folders\n",
    )?;
    let saved = Config::save_favorite_spaces_path(
        &["/src/web".into(), "/src/api".into(), "  ".into()],
        &path,
    )?;
    assert_eq!(saved, ["/src/api", "/src/web"]);
    let text = fs::read_to_string(&path)?;
    assert!(text.contains("# keep\ntheme = 'Nord' # mine\n"), "{text}");
    assert!(text.contains("] # folders"), "{text}");
    let config = Config::parse(&text)?;
    assert_eq!(config.favorite_spaces, saved);
    assert_eq!(config.theme, "Nord");
    Ok(())
}

#[test]
fn a_malformed_favorites_list_is_refused_and_left_as_it_is() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("local.toml");
    for original in [
        "favorite_spaces = '/src/api'\n",
        "favorite_spaces = ['/src/api', 3]\n",
    ] {
        fs::write(&path, original)?;
        let Err(error) = Config::save_favorite_spaces_path(&["/src/web".into()], &path) else {
            anyhow::bail!("{original:?} was accepted");
        };
        assert!(
            matches!(
                &error,
                crate::Error::Path { path: failed, source }
                    if *failed == path
                        && matches!(**source, crate::Error::Settings(Error::InvalidFavoriteSpaces))
            ),
            "{error:?}"
        );
        assert_eq!(fs::read_to_string(&path)?, original);
    }
    Ok(())
}
