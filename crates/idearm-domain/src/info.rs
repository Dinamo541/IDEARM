//! Identity and version of IDEARM, available without depending on the user interface.

pub const NAME: &str = "IDEARM";

/// Version of the domain crate, which is the workspace version.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
