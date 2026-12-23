//! Source-bound Live Editor analysis views (MH-06, MH-09, MH-12, MH-14/MH-25, MH-26).
mod comparison;
mod guide;
mod render_dashboard;
mod render_dev;
mod render_roles;
mod scoring;
mod state;
#[cfg(test)]
mod tests;

pub(super) use crate::live_review::model_key;
pub(super) use scoring::{
    ConcreteRoleEval, build_rca_input, inspect_live_ability, position_strengths_weaknesses,
    strengths_and_weaknesses,
};
pub(super) use state::{DevAction, LiveAnalysisKey, LiveAnalysisState, analysis_key};
