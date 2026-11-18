//! Native formatted documents with presentation supplied by editable components.
mod document;
mod state;
mod view;
pub use document::{TextViewAlignment, TextViewDocument, TextViewFormat, TextViewLink, TextViewNode, TextViewNodeKind, TextViewParseError};
pub use state::TextViewState;
pub use view::{ListMarkerStyle,TextView,TextViewAppearance,TextViewTextAppearance,TaskToggle};
