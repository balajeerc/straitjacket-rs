//! Boot the library once, with the default environment.
//!
//! This is the test that proves the template's wiring works on a fresh clone:
//! environment defaults, logger installation and the greet/run path.

use straitjacket::{greet, main};

#[test]
fn greet_addresses_the_name_it_is_given() {
    assert_eq!(greet("world"), "Hello, world!");
}

#[test]
fn main_boots_with_the_default_environment() {
    // The default environment (development, info) needs no variables.
    assert!(main().is_ok(), "main() must boot with no environment set");
}
