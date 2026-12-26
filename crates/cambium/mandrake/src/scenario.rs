use cambium::history::History;
use cambium::{FileEvent, FileRequest, MemoryClipboard, OpenedFile, SharedClipboard};
use cambium_rootstock::{FileAnswer, FileChooser};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

/// How many steps a script that failed tells of.
const LAST_STEPS: usize = 8;

/// What was last done to the window. What was tried again and again is told once.
pub(crate) fn last_steps(history: &History) -> impl Iterator<Item = String> + use<> {
    let mut steps: Vec<(String, usize)> = Vec::new();
    for record in history.records() {
        let step = record.to_string();
        match steps.last_mut() {
            Some((last, times)) if *last == step => *times += 1,
            _ => steps.push((step, 1)),
        }
    }
    let before = steps.len().saturating_sub(LAST_STEPS);
    let last = steps.into_iter().skip(before);
    last.map(|(step, times)| match times {
        1 => format!("history: {step}"),
        _ => format!("history: {step}, {times} times"),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneConfig {
    pub scenario: PathBuf,
    pub capture_dir: Option<PathBuf>,
    pub receipt: Option<PathBuf>,
}

impl LaneConfig {
    pub fn from_env(prefix: &str) -> Option<Self> {
        let var = |suffix: &str| std::env::var_os(format!("{prefix}_{suffix}")).map(PathBuf::from);
        Some(Self {
            scenario: var("SCENARIO")?,
            capture_dir: var("CAPTURE_DIR"),
            receipt: var("RECEIPT"),
        })
    }

    pub fn receipt_path(&self) -> Option<PathBuf> {
        self.receipt.clone().or_else(|| {
            self.capture_dir
                .as_ref()
                .map(|dir| dir.join("scenario.done"))
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureRecord {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub digest: u64,
    pub blank: bool,
    pub file: Option<PathBuf>,
}

pub(crate) type FileReader = fn(&Path) -> Option<OpenedFile>;

pub(crate) struct ScriptFiles {
    pub config: LaneConfig,
    reader: FileReader,
    parked: Rc<RefCell<Option<FileAnswer>>>,
    installed: bool,
}

struct ParkedFiles(Rc<RefCell<Option<FileAnswer>>>);
impl FileChooser for ParkedFiles {
    fn open(&mut self, _: &FileRequest, answer: FileAnswer) {
        if let Some(earlier) = self.0.borrow_mut().replace(answer) {
            earlier.send(FileEvent::default());
        }
    }
}

impl ScriptFiles {
    pub fn new(config: LaneConfig, reader: FileReader) -> Self {
        Self {
            config,
            reader,
            parked: Rc::default(),
            installed: false,
        }
    }
    /// A script answers for the system: its own files, and a clipboard that isn't the person's.
    pub fn install(
        &mut self,
        files: &mut Option<Box<dyn FileChooser>>,
        clipboard: &mut Option<SharedClipboard>,
    ) {
        if !self.installed {
            *files = Some(Box::new(ParkedFiles(self.parked.clone())));
            *clipboard = Some(SharedClipboard::new(MemoryClipboard::default()));
            self.installed = true;
        }
    }
    pub fn answer(&mut self, argument: &str) -> Result<(), String> {
        let answer = self
            .parked
            .borrow_mut()
            .take()
            .ok_or_else(|| "no file request is waiting".to_string())?;
        if argument == "cancel" {
            answer.send(FileEvent::default());
        } else {
            let path = self
                .config
                .scenario
                .parent()
                .unwrap_or(Path::new("."))
                .join(argument);
            let file = (self.reader)(&path)
                .ok_or_else(|| format!("file {} unreadable", path.display()))?;
            answer.send(FileEvent { files: vec![file] });
        }
        Ok(())
    }
    pub fn capture_path(&self, name: &str) -> Option<PathBuf> {
        self.config.capture_dir.as_ref().map(|dir| {
            let safe: String = name
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            dir.join(format!("{safe}.png"))
        })
    }
}
