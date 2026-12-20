pub(crate) fn sin(x: f32) -> f32 {
    libm::sinf(x)
}

pub(crate) fn cos(x: f32) -> f32 {
    libm::cosf(x)
}

pub(crate) fn sin_cos(x: f32) -> (f32, f32) {
    libm::sincosf(x)
}

pub(crate) fn ln(x: f32) -> f32 {
    libm::logf(x)
}
