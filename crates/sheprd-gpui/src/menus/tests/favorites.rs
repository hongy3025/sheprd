use super::*;

#[test]
fn favorites_menu_lists_each_folder_and_opens_it() {
    let folders = vec!["/src/api".to_owned(), "C:\\src\\web".to_owned()];
    let config = Config {
        favorite_spaces: folders.clone(),
        ..Config::default()
    };
    let favorites = menus(&config)
        .into_iter()
        .find(|menu| menu.name.as_ref() == "Favorites")
        .unwrap();
    let items: Vec<_> = favorites
        .items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Action {
                name,
                action,
                disabled,
                ..
            } => Some((name.to_string(), action, *disabled)),
            _ => None,
        })
        .collect();
    assert_eq!(items.len(), folders.len());
    for ((name, action, disabled), folder) in items.iter().zip(&folders) {
        assert_eq!(name, folder);
        assert!(!disabled, "{folder}");
        assert!(
            action.partial_eq(&OpenFavoriteSpace {
                path: folder.clone(),
            }),
            "{folder}"
        );
    }
}

#[test]
fn an_empty_favorites_menu_offers_a_disabled_placeholder() {
    let favorites = menus(&Config::default())
        .into_iter()
        .find(|menu| menu.name.as_ref() == "Favorites")
        .unwrap();
    let [
        MenuItem::Action {
            name,
            disabled,
            action,
            ..
        },
    ] = favorites.items.as_slice()
    else {
        panic!("empty Favorites menu: {:?}", favorites.items.len());
    };
    assert_eq!(name.as_ref(), "No favorites yet");
    assert!(*disabled);
    assert!(action.partial_eq(&OpenFavoriteSpace {
        path: String::new(),
    }));
}

#[test]
fn adding_a_favorite_reinstalls_the_menu() {
    let old = Config::default();
    let mut new = old.clone();
    new.favorite_spaces.push("/src/api".into());
    assert!(changed(&old, &new));
}
