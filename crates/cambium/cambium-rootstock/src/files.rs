use std::sync::{Arc, Mutex};

use cambium::{FileEvent, FileRequest};

use crate::{HostWake, NodeId};

pub(crate) type FileAnswers = Arc<Mutex<Vec<(NodeId, FileEvent)>>>;

pub trait FileChooser {
    fn open(&mut self, request: &FileRequest, answer: FileAnswer);
}

pub struct FileAnswer {
    node: NodeId,
    answers: FileAnswers,
    wake: HostWake,
}

impl FileAnswer {
    pub(crate) fn new(node: NodeId, answers: FileAnswers, wake: HostWake) -> Self {
        Self {
            node,
            answers,
            wake,
        }
    }

    pub fn send(self, event: FileEvent) {
        if let Ok(mut answers) = self.answers.lock() {
            answers.push((self.node, event));
        }
        self.wake.wake();
    }
}
