//! Runs the unit tests inside `examples/error_handling.rs`.
//!
//! An example's own `#[cfg(test)]` module does not run from `cargo test`, so the example
//! file is mounted here as a module instead.

#[allow(dead_code)]
#[path = "../examples/error_handling.rs"]
mod error_handling;
