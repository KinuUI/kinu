use gpui::{Div, Styled, div};

/// Creates a relatively positioned surface whose width determines its height.
/// Explicit caller styles are applied after this ratio through native style methods.
pub fn aspect_ratio(ratio: f32) -> Div {
    assert!(
        ratio.is_finite() && ratio > 0.,
        "Aspect ratio must be finite and greater than zero: {ratio}"
    );
    div().relative().aspect_ratio(ratio)
}
