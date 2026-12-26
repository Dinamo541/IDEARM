//! The tools this machine offers: finding them, identifying them and remembering
//! the ones the user registered.

pub mod binary_scanner;
pub mod detector;
mod registry;

pub use detector::{DetectedTools, SystemToolDetector};
pub use registry::DefaultToolRegistry;
