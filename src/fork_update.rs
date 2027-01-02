// Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
// SPDX-License-Identifier: BSD-3-Clause

//! Updates for this fork, which has no CI. Macs and Windows
//! x86_64 download the fork's GitHub release; other machines build the fork's
//! branch from source.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Deserialize;

const DEFAULT_REPOSITORY: &str = "https://github.com/taketnt/herdr";
const DEFAULT_BRANCH: &str = "master";
const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/taketnt/herdr/releases/latest/download/fork-release.json";
const BUILD_SCRIPT: &str = include_str!("../scripts/fork/install.sh");

const ASSET: Option<&str> = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some("macos-aarch64")
} else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
    Some("macos-x86_64")
} else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
    Some("windows-x86_64")
} else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
    Some("windows-aarch64")
} else {
    None
};

/// A published or freshly built update.
// The Windows installer does not need the protocols that server handoff reads.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) struct Update {
    pub version: String,
    pub protocol: u32,
    pub endpoint_protocol_generation: u32,
    pub url: String,
    pub sha256: String,
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    commit: String,
    protocol: u32,
    endpoint_protocol_generation: u32,
    assets: BTreeMap<String, Asset>,
}

#[derive(Deserialize)]
struct Asset {
    url: String,
    sha256: String,
}

#[derive(Deserialize)]
struct BuildStatus {
    version: String,
    protocol: u32,
    endpoint_protocol_generation: u32,
}

fn setting(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn fetch_manifest() -> Result<Manifest, String> {
    let url = setting("HERDR_FORK_MANIFEST_URL", DEFAULT_MANIFEST_URL);
    let output = crate::noninteractive_process::curl_command()
        .args([
            "-sfL",
            "--retry",
            "3",
            "--connect-timeout",
            "10",
            "--max-time",
            "20",
        ])
        .arg(&url)
        .output()
        .map_err(|err| format!("failed to run curl: {err}"))?;
    if !output.status.success() {
        return Err(format!("no fork release found at {url}"));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|err| format!("failed to parse the fork release: {err}"))
}

/// Version of the update when it differs from the running build.
pub(crate) fn newer_version() -> Result<Option<String>, String> {
    if ASSET.is_some() {
        let manifest = fetch_manifest()?;
        return Ok((!is_running(&manifest.commit)).then_some(manifest.version));
    }
    Ok(newer_branch_commit()?
        .map(|commit| format!("{}-fork.{commit}", crate::build_info::BASE_VERSION)))
}

/// The update to install, building it first on source platforms.
pub(crate) fn update() -> Result<Option<Update>, String> {
    let Some(asset) = ASSET else {
        return match newer_branch_commit()? {
            Some(_) => build().map(Some),
            None => Ok(None),
        };
    };
    let mut manifest = fetch_manifest()?;
    if is_running(&manifest.commit) {
        return Ok(None);
    }
    let download = manifest
        .assets
        .remove(asset)
        .ok_or_else(|| format!("the fork release has no {asset} binary"))?;
    Ok(Some(Update {
        version: manifest.version,
        protocol: manifest.protocol,
        endpoint_protocol_generation: manifest.endpoint_protocol_generation,
        url: download.url,
        sha256: download.sha256,
    }))
}

fn is_running(commit: &str) -> bool {
    commit.starts_with(crate::build_info::FORK_COMMIT)
}

/// Short commit of the fork branch when it differs from the running build.
fn newer_branch_commit() -> Result<Option<String>, String> {
    let repository = setting("HERDR_FORK_REPO", DEFAULT_REPOSITORY);
    let branch = setting("HERDR_FORK_BRANCH", DEFAULT_BRANCH);
    let output = crate::noninteractive_process::command("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["ls-remote", "--exit-code"])
        .arg(&repository)
        .arg(format!("refs/heads/{branch}"))
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("failed to run git: {err}"))?;
    if !output.status.success() {
        return Err(format!("failed to read {branch} of {repository}"));
    }
    newer_than(
        &String::from_utf8_lossy(&output.stdout),
        crate::build_info::FORK_COMMIT,
    )
}

fn newer_than(ls_remote: &str, current: &str) -> Result<Option<String>, String> {
    let commit = ls_remote
        .split_whitespace()
        .next()
        .filter(|commit| commit.len() >= 40 && commit.chars().all(|ch| ch.is_ascii_hexdigit()))
        .ok_or("git ls-remote returned no commit")?;
    Ok((!commit.starts_with(current)).then(|| commit.chars().take(8).collect()))
}

fn build() -> Result<Update, String> {
    let script = std::env::temp_dir().join(format!("herdr-fork-build-{}.sh", std::process::id()));
    std::fs::write(&script, BUILD_SCRIPT)
        .map_err(|err| format!("failed to write the build script: {err}"))?;
    // Progress is on stderr, which stays on the terminal.
    let output = std::process::Command::new("sh")
        .arg(&script)
        .arg("build")
        .stderr(Stdio::inherit())
        .output();
    let _ = std::fs::remove_file(&script);
    let output = output.map_err(|err| format!("failed to run the build script: {err}"))?;
    if !output.status.success() {
        return Err("building the fork failed; see the output above".into());
    }
    let binary = built_binary(&String::from_utf8_lossy(&output.stdout))?;

    let output = crate::noninteractive_process::command(&binary)
        .args(["status", "client", "--json"])
        .output()
        .map_err(|err| format!("failed to run the new build: {err}"))?;
    if !output.status.success() {
        return Err("the new build failed to report its version".into());
    }
    let status: BuildStatus = serde_json::from_slice(&output.stdout)
        .map_err(|err| format!("failed to parse the new build's status: {err}"))?;
    Ok(Update {
        version: status.version,
        protocol: status.protocol,
        endpoint_protocol_generation: status.endpoint_protocol_generation,
        url: file_url(&binary),
        sha256: crate::checksum::file_sha256(&binary)
            .map_err(|err| format!("failed to hash the new build: {err}"))?,
    })
}

fn built_binary(stdout: &str) -> Result<PathBuf, String> {
    stdout
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("binary="))
        .map(PathBuf::from)
        .ok_or_else(|| "the build script did not report the binary".into())
}

/// `file://` URL for curl, so local builds go through the normal download path.
fn file_url(path: &Path) -> String {
    let path = path
        .to_string_lossy()
        .replace('%', "%25")
        .replace(' ', "%20")
        .replace('#', "%23")
        .replace('?', "%3F");
    format!("file:///{}", path.trim_start_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_a_commit_only_when_the_branch_moved() {
        let line = "0123456789abcdef0123456789abcdef01234567\trefs/heads/master\n";
        assert_eq!(newer_than(line, "01234567"), Ok(None));
        assert_eq!(newer_than(line, "deadbeef"), Ok(Some("01234567".into())));
        assert!(newer_than("", "deadbeef").is_err());
    }

    #[test]
    fn reads_the_release_manifest() {
        let manifest: Manifest = serde_json::from_str(
            r#"{"version":"1.0.0-fork.abc","commit":"abc","protocol":22,
                "endpoint_protocol_generation":1,
                "assets":{"macos-aarch64":{"url":"u","sha256":"s"}}}"#,
        )
        .expect("manifest");
        assert_eq!(manifest.assets["macos-aarch64"].url, "u");
    }

    #[test]
    fn reads_the_built_binary_and_escapes_its_url() {
        let binary = built_binary("noise\nbinary=/a b/#1\npackage=/x\n").expect("binary");
        assert_eq!(file_url(&binary), "file:///a%20b/%231");
        assert!(built_binary("noise\n").is_err());
    }
}
