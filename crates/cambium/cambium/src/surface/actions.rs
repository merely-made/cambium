#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceActionChoice {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceActionInput {
    Choice(Vec<SurfaceActionChoice>),
    Text { max_bytes: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceActionField {
    pub name: String,
    pub label: String,
    pub description: String,
    pub required: bool,
    pub input: SurfaceActionInput,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceActionOffer {
    pub id: String,
    pub label: String,
    pub explanation: String,
    pub submit_label: String,
    pub fields: Vec<SurfaceActionField>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceActions {
    pub target: String,
    pub offers: Vec<SurfaceActionOffer>,
    pub status: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceActionSubmission {
    pub target: String,
    pub action: String,
    pub values: Vec<(String, String)>,
}
