#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ViewId(u64);

impl ViewId {
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    #[must_use]
    pub const fn routing_id(self) -> u64 {
        self.0
    }
}

pub trait ViewPathTracker {
    fn push_id(&mut self, id: ViewId);
    fn pop_id(&mut self);

    fn view_path(&mut self) -> &[ViewId];

    fn with_id<R>(&mut self, id: ViewId, builder: impl FnOnce(&mut Self) -> R) -> R {
        self.push_id(id);
        let res = builder(self);
        self.pop_id();
        res
    }
}
