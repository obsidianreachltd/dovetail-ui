//! M27 prototype: packaging an application for installing. Its report is
//! `docs/architecture/package-prototype.md`.
//!
//! Throw-away code: M27's real packaging replaces it once D0035 is
//! decided.

pub mod archive;
pub mod finish;
pub mod icons;
pub mod identity;
pub mod install;
pub mod json;
pub mod linux;
pub mod macos;
pub mod res;
