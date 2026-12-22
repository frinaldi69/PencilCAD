//! The app's container moves: iOS gives it a new name each time the app is installed again, as an app
//! signed for a week is. The settings (the recent designs) and the unsaved designs name files in it,
//! so they follow it.

/// Where iOS keeps the apps' containers. The container's name comes after it.
const CONTAINERS: &str = "/Containers/Data/Application/";

/// Bring what the app wrote in earlier runs up to date with where the container is now. Before
/// anything reads it.
#[cfg(target_os = "ios")]
pub fn follow() {
    let (Some(dir), Some(home)) = (crate::paths::settings(), crate::paths::home()) else { return };
    let Some(name) = home.file_name().and_then(|n| n.to_str()) else { return };
    let files = [dir.join("recovery"), dir].into_iter().filter_map(|folder| std::fs::read_dir(folder).ok()).flatten().flatten();
    for file in files.map(|entry| entry.path()).filter(|file| file.extension().is_some_and(|e| e == "json" || e == "ron")) {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let moved = moved_to(name, &text);
        if moved != text {
            let _ = std::fs::write(&file, moved);
        }
    }
}

/// `text` with each path in the container, whatever its name was, in the one called `name`.
fn moved_to(name: &str, text: &str) -> String {
    let mut parts = text.split(CONTAINERS);
    let mut moved = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        moved.push_str(CONTAINERS);
        // Every name is as long: they are UUIDs.
        match part.split_at_checked(name.len()) {
            Some((_, rest)) => moved.extend([name, rest]),
            None => moved.push_str(part),
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::moved_to;

    #[test]
    fn paths_follow_the_container() {
        let (before, now) = ("0F1C2D3E-0000-4A5B-8C7D-111111111111", "9A8B7C6D-0000-4E5F-8A9B-222222222222");
        let settings = |name: &str| {
            format!(
                r#"("prefs": "{{\"recent\":[\"/private/var/mobile/Containers/Data/Application/{name}/Documents/bracket.sc\",\"/private/var/mobile/Library/Mobile Documents/com~apple~CloudDocs/lid.sc\",\"/var/mobile/Containers/Data/Application/{name}/Documents/box.sc\"]}}")"#
            )
        };
        assert_eq!(moved_to(now, &settings(before)), settings(now));
        assert_eq!(moved_to(now, &settings(now)), settings(now));
        assert_eq!(moved_to(now, "/Containers/Data/Application/short"), "/Containers/Data/Application/short");
    }
}
