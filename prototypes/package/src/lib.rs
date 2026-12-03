//! M27 prototype: packaging an application for installing. Its report is
//! `docs/architecture/package-prototype.md`.
//!
//! Throw-away code: M27's real packaging replaces it once D0035 is
//! decided.

// A throw-away prototype, kept for its report: it is not held to the
// API rules of the framework crates (M30).
#![allow(missing_debug_implementations, clippy::missing_errors_doc)]

pub mod archive;
pub mod finish;
pub mod icons;
pub mod identity;
pub mod install;
pub mod json;
pub mod linux;
pub mod macos;
pub mod res;
