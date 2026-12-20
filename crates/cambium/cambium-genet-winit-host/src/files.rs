use std::path::PathBuf;

use cambium::{FileEvent, FileRequest, OpenedFile};
use cambium_rootstock::{FileAnswer, FileChooser};

#[derive(Default)]
pub struct DialogFileChooser;

impl FileChooser for DialogFileChooser {
    fn open(&mut self, request: &FileRequest, answer: FileAnswer) {
        answer.send(FileEvent {
            files: choose(request),
        });
    }
}

fn choose(request: &FileRequest) -> Vec<OpenedFile> {
    use light_file_dialog::dialog::{Dialog, OpenFileDialog};

    if !graphical_dialog_available() {
        return Vec::new();
    }
    let patterns: Vec<String> = request
        .filter
        .extensions
        .iter()
        .map(|extension| format!("*.{extension}"))
        .collect();
    let patterns: Vec<&str> = patterns.iter().map(String::as_str).collect();
    let mut dialog = OpenFileDialog::new("Open").filter(&patterns);
    if request.filter.multiple {
        dialog = dialog.multiple();
    }
    dialog
        .show()
        .map(|chosen| {
            chosen
                .split('|')
                .filter(|path| !path.is_empty())
                .filter_map(|path| read_file(std::path::Path::new(path)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn choose_save_path(title: &str, suggested_name: &str, extensions: &[&str]) -> Option<PathBuf> {
    use light_file_dialog::dialog::{Dialog, SaveFileDialog};

    if !graphical_dialog_available() {
        return None;
    }
    let patterns: Vec<String> = extensions
        .iter()
        .map(|extension| format!("*.{extension}"))
        .collect();
    let patterns: Vec<&str> = patterns.iter().map(String::as_str).collect();
    SaveFileDialog::new(title)
        .default_path(suggested_name)
        .filter(&patterns)
        .show()
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

fn graphical_dialog_available() -> bool {
    use light_file_dialog::dialog::DialogBackend;

    light_file_dialog::set_verbose(0);
    light_file_dialog::set_silent(1);
    light_file_dialog::set_force_console(0);
    DialogBackend::query().graphic
}

pub fn read_file(path: &std::path::Path) -> Option<OpenedFile> {
    let bytes = std::fs::read(path).ok()?;
    let last_modified_ms = std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|since| since.as_millis() as u64);
    Some(OpenedFile {
        name: path.file_name()?.to_string_lossy().into_owned(),
        media_type: None,
        last_modified_ms,
        bytes,
    })
}
