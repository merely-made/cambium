//! What an app has fixed of the system's preferences, in a file of its own.

use std::io;
use std::path::Path;

use cambium::preferences::PreferenceChoices;

/// Its usual name, beside the file with the theme's choice.
pub const PREFERENCE_FILE: &str = "preferences.json";

/// Nothing is fixed where there is no file.
pub fn read_preferences(path: &Path) -> io::Result<PreferenceChoices> {
    match std::fs::read(path) {
        Ok(text) => Ok(serde_json::from_slice(&text)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(PreferenceChoices::default()),
        Err(error) => Err(error),
    }
}

/// Takes the place of the file only once all of it is written.
pub fn write_preferences(path: &Path, choices: &PreferenceChoices) -> io::Result<()> {
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty());
    if let Some(folder) = folder {
        std::fs::create_dir_all(folder)?;
    }
    let staged = path.with_extension("json.new");
    std::fs::write(&staged, serde_json::to_vec_pretty(choices)?)?;
    std::fs::rename(&staged, path)
}

#[cfg(test)]
mod tests {
    use cambium::preferences::Contrast;

    use super::*;

    #[test]
    fn choices_come_back_as_they_were_written() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("app").join(PREFERENCE_FILE);
        assert_eq!(read_preferences(&path).unwrap(), Default::default());
        let choices = PreferenceChoices {
            contrast: Some(Contrast::More),
            text_scale: Some(1.5),
            ..PreferenceChoices::default()
        };
        for choices in [choices, PreferenceChoices::default()] {
            write_preferences(&path, &choices).unwrap();
            assert_eq!(read_preferences(&path).unwrap(), choices);
        }
        let files = std::fs::read_dir(path.parent().unwrap()).unwrap();
        assert_eq!(files.count(), 1, "nothing stays beside it");
    }

    #[test]
    fn a_file_that_cannot_be_read_stays_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(PREFERENCE_FILE);
        let text = "{\"contrast\":\"lots\"}";
        std::fs::write(&path, text).unwrap();
        assert!(read_preferences(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }
}
