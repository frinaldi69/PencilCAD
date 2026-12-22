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
    // The name it had in the last run, which the app's first versions didn't keep.
    let note = dir.join("container");
    let before = std::fs::read_to_string(&note).ok();
    if before.as_deref() == Some(name) {
        return;
    }
    let files = [dir.join("recovery"), dir].into_iter().filter_map(|folder| std::fs::read_dir(folder).ok()).flatten().flatten();
    for file in files.map(|entry| entry.path()).filter(|file| file.extension().is_some_and(|e| e == "json" || e == "ron")) {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let moved = moved(before.as_deref(), name, &text);
        if moved != text {
            let _ = std::fs::write(&file, moved);
        }
    }
    let _ = std::fs::write(note, name);
}

/// `text` with the paths in the container `before` in the one called `now`. Other apps' containers,
/// where a design may be too, keep their names; all count as this app's when `before` isn't known.
fn moved(before: Option<&str>, now: &str, text: &str) -> String {
    let mut parts = text.split(CONTAINERS);
    let mut moved = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        moved.push_str(CONTAINERS);
        // Every name is as long: they are UUIDs.
        match part.split_at_checked(now.len()) {
            Some((name, rest)) if before.is_none_or(|before| name == before) => moved.extend([now, rest]),
            _ => moved.push_str(part),
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::moved;

    #[test]
    fn paths_follow_the_container() {
        let (before, now, other) =
            ("0F1C2D3E-0000-4A5B-8C7D-111111111111", "9A8B7C6D-0000-4E5F-8A9B-222222222222", "5E4D3C2B-0000-4F1E-9D8C-333333333333");
        let settings = |name: &str, other: &str| {
            format!(
                r#"("prefs": "{{\"recent\":[\"/private/var/mobile/Containers/Data/Application/{name}/Documents/bracket.sc\",\"/private/var/mobile/Library/Mobile Documents/com~apple~CloudDocs/lid.sc\",\"/private/var/mobile/Containers/Data/Application/{other}/Documents/lid.step\",\"/var/mobile/Containers/Data/Application/{name}/Documents/box.sc\"]}}")"#
            )
        };
        assert_eq!(moved(Some(before), now, &settings(before, other)), settings(now, other), "another app's folder stays");
        assert_eq!(moved(None, now, &settings(before, now)), settings(now, now), "from a version that didn't keep the name");
        assert_eq!(moved(Some(before), now, "/Containers/Data/Application/short"), "/Containers/Data/Application/short");
    }
}
