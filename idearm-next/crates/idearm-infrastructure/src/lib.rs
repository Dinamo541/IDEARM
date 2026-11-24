//! IDEARM infrastructure: the adapters that implement the domain ports with real
//! files and processes. Nothing here knows about the user interface.

mod failure;
pub mod persistence;
pub mod process;
pub mod tools;
pub mod workspace;

#[cfg(test)]
mod testing;

/// Whether a build configuration name can be a folder under `build/`: a letter,
/// then letters, digits, `_` or `-`.
fn is_configuration_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters.next().is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}
