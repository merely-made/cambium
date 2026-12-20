use crate::{Ctx, Product, Viewport};
use cambium_rootstock::PresentedFrame;
use serde::Serialize;
use std::{collections::BTreeMap, io};

#[derive(Serialize)]
pub struct CaptureProjection {
    pub fields: BTreeMap<String, String>,
    pub viewport: Option<Viewport>,
    pub product: serde_json::Value,
}

pub type CaptureObserverFn<P> =
    Box<dyn FnOnce(&Ctx<'_, P>, PresentedFrame) -> Result<CaptureProjection, String>>;

pub struct CaptureObserver<P: Product> {
    pub run: String,
    pub observe: CaptureObserverFn<P>,
}

#[derive(Clone, Copy, Debug)]
pub struct CaptureProjectionLimits {
    pub max_projection_bytes: usize,
    pub max_total_bytes: usize,
    pub max_captures: usize,
}
impl Default for CaptureProjectionLimits {
    fn default() -> Self {
        Self {
            max_projection_bytes: 65_536,
            max_total_bytes: 1_048_576,
            max_captures: 128,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Presentation {
    pub host: u64,
    pub sequence: u64,
    pub width: u32,
    pub height: u32,
    pub layout_scale: f32,
}
impl From<PresentedFrame> for Presentation {
    fn from(value: PresentedFrame) -> Self {
        Self {
            host: value.host,
            sequence: value.sequence,
            width: value.width,
            height: value.height,
            layout_scale: value.layout_scale,
        }
    }
}

#[derive(Serialize)]
pub struct CapturePairing {
    pub run: String,
    pub request: u64,
    pub presentation: Presentation,
    pub product_projection: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureRequest {
    pub run: String,
    pub request: u64,
}

pub(crate) struct SealedProjection {
    pub presentation: PresentedFrame,
    pub projection: CaptureProjection,
    pub encoded_bytes: usize,
}

pub(crate) fn encoded_size(value: &impl Serialize, limit: usize) -> Result<usize, String> {
    struct Counter {
        bytes: usize,
        limit: usize,
    }
    impl io::Write for Counter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let next = self
                .bytes
                .checked_add(bytes.len())
                .filter(|next| *next <= self.limit)
                .ok_or_else(|| io::Error::other("capture projection byte limit exceeded"))?;
            self.bytes = next;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut counter = Counter { bytes: 0, limit };
    serde_json::to_writer(&mut counter, value).map_err(|error| error.to_string())?;
    Ok(counter.bytes)
}

pub(crate) fn seal_projection(
    run: &str,
    request: u64,
    expected: PresentedFrame,
    actual: PresentedFrame,
    projection: Result<CaptureProjection, String>,
    limit: usize,
) -> Result<SealedProjection, String> {
    if actual != expected {
        return Err("capture presentation changed after preparation".into());
    }
    let projection = projection?;
    #[derive(Serialize)]
    struct Admission<'a> {
        run: &'a str,
        request: u64,
        presentation: Presentation,
        projection: &'a CaptureProjection,
    }
    let encoded_bytes = encoded_size(
        &Admission {
            run,
            request,
            presentation: actual.into(),
            projection: &projection,
        },
        limit,
    )?;
    Ok(SealedProjection {
        presentation: actual,
        projection,
        encoded_bytes,
    })
}

#[cfg(test)]
mod tests;
