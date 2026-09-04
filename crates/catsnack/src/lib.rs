//! Deterministic, capability-rooted catsnack planning and rendering.

mod diagnostic;
mod limits;
mod plan;
mod render;
mod syntax;
mod target_os;

pub use diagnostic::{CatsnackError, DiagnosticCode, IncludeFrame, SourceLocation};
pub use limits::Limits;
pub use plan::{FileRoot, Plan, Planner, Reference};
pub use render::{ConditionalSelection, RenderEvent, RenderEventKind, Rendered, render};
pub use syntax::{IncludePolicy, SourceSpan, SyntaxProfile};
pub use target_os::TargetOs;
