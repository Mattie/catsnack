//! Deterministic, capability-rooted Catsnack planning and rendering.

mod diagnostic;
mod limits;
mod plan;
mod render;
mod syntax;

pub use diagnostic::{CatsnackError, DiagnosticCode, IncludeFrame, SourceLocation};
pub use limits::Limits;
pub use plan::{FileRoot, Plan, Planner, Reference};
pub use render::{RenderEvent, RenderEventKind, Rendered, render};
pub use syntax::{SourceSpan, SyntaxProfile};
