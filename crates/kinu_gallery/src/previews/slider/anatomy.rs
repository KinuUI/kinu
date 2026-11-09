use gpui::{IntoElement, div, prelude::*, px};
use kinu_ui::{Slider, SliderScale, SliderThumb, SliderTrack, SliderValue};

pub fn anatomy() -> impl IntoElement {
    Slider::new(
        "volume",
        SliderValue::Single(25.),
        SliderScale::new(0., 100., 1., 10.),
        SliderTrack::new(div()).w_full().h(px(4.)),
    )
    .w(px(224.))
    .h(px(28.))
    .thumb(SliderThumb::new("volume-thumb", "Volume").size(px(16.)))
}
