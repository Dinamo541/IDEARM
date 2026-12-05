//! Checks both DOS toolchain families make on the installations a registry returns.

use std::cmp::Ordering;
use std::sync::LazyLock;

use idearm_domain::CodedError;
use idearm_domain::model::ToolInstallation;
use idearm_domain::port::ToolRegistry;
use regex::Regex;

static CONSTRAINT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(>=|=)?\s*(\d+(?:\.\d+)*)$").unwrap());
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)*").unwrap());

/// The registered installation of a tool, whose program must still exist.
pub(crate) fn required(registry: &dyn ToolRegistry, id: &str) -> Result<ToolInstallation, CodedError> {
    let installation = registry.find(id).ok_or_else(|| {
        CodedError::new(
            "toolchain.not-found",
            format!("Register your own {id} installation before building."),
        )
        .with_arguments([id])
    })?;
    if !installation.executable.is_file() {
        let executable = installation.executable.display().to_string();
        return Err(CodedError::new(
            "toolchain.invalid-path",
            format!("The registered {id} executable does not exist: {executable}"),
        )
        .with_arguments([id.to_string(), executable]));
    }
    Ok(installation)
}

/// Checks the installed version against the project's constraint: an exact
/// version, `>=` a version, or `*`. `product` names the assembler in messages.
pub(crate) fn check_version(installed: &str, requested: &str, product: &str) -> Result<(), CodedError> {
    if requested.trim().is_empty() || requested == "*" {
        return Ok(());
    }
    let constraint = CONSTRAINT.captures(requested).ok_or_else(|| {
        CodedError::new(
            "toolchain.version-constraint",
            format!("Supported version constraints are exact versions, >= versions, or *: {requested}"),
        )
        .with_arguments([requested])
    })?;
    let actual = VERSION.find(installed).ok_or_else(|| {
        CodedError::new(
            "toolchain.version-unknown",
            format!("Cannot verify the registered {product} version: {installed}"),
        )
        .with_arguments([installed])
    })?;
    let left: Vec<&str> = actual.as_str().split('.').collect();
    let right: Vec<&str> = constraint[2].split('.').collect();
    let mut comparison = Ordering::Equal;
    for index in 0..left.len().max(right.len()) {
        comparison = compare_numbers(left.get(index).unwrap_or(&"0"), right.get(index).unwrap_or(&"0"));
        if comparison != Ordering::Equal {
            break;
        }
    }
    let at_least = constraint.get(1).is_some_and(|operator| operator.as_str() == ">=");
    let satisfied = if at_least {
        comparison != Ordering::Less
    } else {
        comparison == Ordering::Equal
    };
    if !satisfied {
        return Err(CodedError::new(
            "toolchain.version-mismatch",
            format!("Registered {product} {installed} does not satisfy {requested}."),
        )
        .with_arguments([installed, requested]));
    }
    Ok(())
}

/// Compares two runs of decimal digits of any length.
fn compare_numbers(left: &str, right: &str) -> Ordering {
    let left = left.trim_start_matches('0');
    let right = right.trim_start_matches('0');
    left.len().cmp(&right.len()).then_with(|| left.cmp(right))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_version_satisfies_a_blank_or_star_constraint() {
        assert!(check_version("unknown", "", "TASM").is_ok());
        assert!(check_version("unknown", "*", "TASM").is_ok());
    }

    #[test]
    fn versions_compare_number_by_number() {
        assert!(check_version("4.1", ">=3.2", "TASM").is_ok());
        assert!(check_version("Version 3.2", ">= 3.2", "TASM").is_ok());
        assert!(check_version("6.11", ">=6.2", "MASM").is_ok());
        assert!(check_version("4.1", "4.1.0", "TASM").is_ok());
        assert!(check_version("4.1", "=4.1", "TASM").is_ok());
        assert_eq!(
            check_version("3.1", ">=3.2", "TASM").unwrap_err().code,
            "toolchain.version-mismatch"
        );
        assert_eq!(
            check_version("4.1", "3.2", "TASM").unwrap_err().code,
            "toolchain.version-mismatch"
        );
    }

    #[test]
    fn unreadable_versions_and_constraints_are_reported() {
        assert_eq!(
            check_version("4.1", "^3.2", "TASM").unwrap_err().code,
            "toolchain.version-constraint"
        );
        let unknown = check_version("latest", ">=3.2", "MASM").unwrap_err();
        assert_eq!(unknown.code, "toolchain.version-unknown");
        assert!(unknown.message.contains("MASM"));
    }
}
