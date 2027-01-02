// Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
// SPDX-License-Identifier: BSD-3-Clause

//! How the agents added by this fork are recognized from their processes.
//! Renaming an agent's binary is a change to its entry here.

use super::Agent;

pub(super) struct Signature {
    pub agent: Agent,
    /// Process names that identify the agent. The first one is the command
    /// that starts it.
    pub process_names: &'static [&'static str],
    /// Also trust the file name of the running executable, which survives a
    /// shortcut symlink of any name.
    pub match_executable: bool,
}

pub(super) const AMATERAS: Signature = Signature {
    agent: Agent::Amateras,
    process_names: &["amato"],
    match_executable: true,
};

const SIGNATURES: &[Signature] = &[AMATERAS];

pub(super) fn agent_for_name(name: &str) -> Option<Agent> {
    SIGNATURES
        .iter()
        .find(|signature| signature.process_names.contains(&name))
        .map(|signature| signature.agent)
}

/// Whether a process of this name is the agent. An agent with a signature runs
/// only under the names listed there; its label alone is not one.
pub(super) fn runs_as(agent: Agent, name: &str) -> bool {
    SIGNATURES
        .iter()
        .find(|signature| signature.agent == agent)
        .is_none_or(|signature| signature.process_names.contains(&name))
}

pub(super) fn matches_executable(agent: Agent) -> bool {
    SIGNATURES
        .iter()
        .any(|signature| signature.agent == agent && signature.match_executable)
}
