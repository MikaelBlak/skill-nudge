//! skill-nudge: suggests which installed Claude Code skills fit a prompt.
//!
//! Flow: scan skill folders -> build a BM25 index over name + description ->
//! clean the prompt -> rank -> keep the top 3 above a cutoff.

pub mod bm25;
pub mod eval;
pub mod frontmatter;
pub mod hook;
pub mod matcher;
pub mod scan;
pub mod text;
