//! Build identity helpers.

pub const BASE_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn channel() -> &'static str {
    non_empty(option_env!("HERDR_BUILD_CHANNEL")).unwrap_or("stable")
}

pub fn build_id() -> Option<&'static str> {
    non_empty(option_env!("HERDR_BUILD_ID"))
}

pub const FORK_COMMIT: &str = env!("HERDR_FORK_COMMIT");

/// Upstream releases lack this fork's changes, so they must never replace it.
pub const fn upstream_updates_enabled() -> bool {
    false
}

pub fn version() -> String {
    format!("{BASE_VERSION}-fork.{FORK_COMMIT}")
}

pub fn is_preview() -> bool {
    channel() == "preview"
}

fn non_empty(value: Option<&'static str>) -> Option<&'static str> {
    value.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_names_the_fork_commit() {
        assert!(!super::FORK_COMMIT.is_empty());
        assert_eq!(
            super::version(),
            format!("{}-fork.{}", super::BASE_VERSION, super::FORK_COMMIT)
        );
        assert!(!super::upstream_updates_enabled());
    }
}
