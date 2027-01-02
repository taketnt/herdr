// Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
// SPDX-License-Identifier: BSD-3-Clause

//! One headless server per process. Hold a read lease through input application.
//! Never block the app loop waiting for a socket thread or vice versa.
use std::sync::{OnceLock, RwLock, RwLockReadGuard};

static SHARED: OnceLock<RwLock<Owner>> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Owner {
    pub automatic: bool,
    pub generation: u64,
}

pub(crate) fn enable() {
    use std::hash::{BuildHasher, RandomState};
    // Not a credential. Separate delayed local commands across process restarts.
    let generation = RandomState::new().hash_one(0u8) & ((1 << 52) - 1);
    SHARED.get_or_init(|| {
        RwLock::new(Owner {
            automatic: false,
            generation: generation + 1,
        })
    });
}

pub(crate) fn shared() -> bool {
    SHARED.get().is_some()
}

pub(crate) fn lease() -> Result<RwLockReadGuard<'static, Owner>, &'static str> {
    SHARED
        .get()
        .ok_or("not_shared")?
        .try_read()
        .map_err(|_| "control_busy")
}

fn switch(lock: &RwLock<Owner>, expected: u64, automatic: bool) -> Result<Owner, &'static str> {
    let mut state = lock.try_write().map_err(|_| "control_busy")?;
    if state.generation != expected {
        return Err("stale_control");
    }
    if state.automatic != automatic {
        state.generation = expected.checked_add(1).ok_or("generation_exhausted")?;
        state.automatic = automatic;
    }
    Ok(*state)
}

/// Local viewers may inspect the running session without acquiring an input lease.
/// Keep the remote supervisor's narrower read surface independent.
pub(crate) fn observation(tcp: bool, method: &str) -> bool {
    matches!(
        method,
        "ping"
            | "session.snapshot"
            | "events.subscribe"
            | "pane.process_info"
            | "agent.list"
            | "pane.list"
    ) || (!tcp
        && matches!(
            method,
            "workspace.list"
                | "workspace.get"
                | "tab.list"
                | "tab.get"
                | "agent.get"
                | "agent.read"
                | "pane.get"
                | "pane.read"
                | "events.wait"
                | "agent.wait"
                | "pane.wait_for_output"
        ))
}

/// Agents keep reporting their own state whoever holds input. These methods
/// never write to a terminal. Local socket only.
pub(crate) fn local_report(tcp: bool, method: &str) -> bool {
    !tcp && matches!(
        method,
        "pane.report_agent"
            | "pane.report_agent_session"
            | "pane.report_metadata"
            | "pane.release_agent"
            | "workspace.report_metadata"
    )
}

impl Owner {
    pub(crate) fn json(self) -> serde_json::Value {
        serde_json::json!({"type":"input_control", "generation":self.generation,
            "owner":if self.automatic { "automation" } else { "manual" }})
    }

    pub(crate) fn allows(self, tcp: bool, method: &str, generation: Option<u64>) -> bool {
        if tcp {
            self.automatic && method == "agent.prompt" && generation == Some(self.generation)
        } else {
            !self.automatic
        }
    }
}

pub(crate) enum Action {
    Pass,
    Reply(serde_json::Value),
    Prompt(String, u64),
}

pub(crate) fn decode(line: &str, tcp: bool) -> Action {
    match SHARED.get() {
        Some(lock) => decode_shared(lock, line, tcp),
        None => Action::Pass,
    }
}

fn decode_shared(lock: &RwLock<Owner>, line: &str, tcp: bool) -> Action {
    use serde_json::{json, Value};
    let Ok(request) = serde_json::from_str::<Value>(line) else {
        return Action::Pass;
    };
    let Some(id) = request["id"].as_str() else {
        return Action::Pass;
    };
    let params = &request["params"];
    let generation = params["generation"].as_u64();
    let result = match request["method"].as_str() {
        Some("control.status") => lock
            .try_read()
            .map(|state| *state)
            .map_err(|_| "control_busy"),
        Some("control.set") if tcp => Err("local_only"),
        Some("control.set") => match (generation, params["owner"].as_str()) {
            (Some(g), Some(owner @ ("manual" | "automation"))) => {
                switch(lock, g, owner == "automation")
            }
            _ => Err("invalid_control"),
        },
        Some("control.prompt") if tcp => {
            if let Some(g) = generation {
                // Only the non-waiting form is admitted; validate with Herdr's
                // typed agent.prompt parser before taking the input lease.
                return Action::Prompt(
                    json!({"id":id, "method":"agent.prompt",
                    "params":{"target":params["target"],"text":params["text"]}})
                    .to_string(),
                    g,
                );
            }
            Err("invalid_control")
        }
        _ => return Action::Pass,
    };
    Action::Reply(match result {
        Ok(state) => json!({"id":id,"result":state.json()}),
        Err(code) => json!({"id":id,"error":{"code":code,"message":"Control request refused"}}),
    })
}

#[test]
fn local_transfer_fences_tcp_and_local_writes() {
    use serde_json::json;
    let initial = Owner {
        automatic: false,
        generation: 7,
    };
    let lock = RwLock::new(initial);
    let decode = |line: &str, tcp| decode_shared(&lock, line, tcp);
    assert!(!initial.automatic);
    assert!(initial.allows(false, "pane.send_input", None));
    let cmd = json!({"id":"x","method":"control.set","params":{"generation":initial.generation,"owner":"automation"}}).to_string();
    assert!(matches!(decode(&cmd,true), Action::Reply(v) if v["error"]["code"]=="local_only"));
    assert!(matches!(decode(&cmd,false), Action::Reply(v) if v["result"]["owner"]=="automation"));
    let auto = *lock.read().unwrap();
    assert!(!auto.allows(false, "pane.send_input", None));
    assert!(!auto.allows(true, "agent.prompt", None));
    assert!(!auto.allows(true, "agent.prompt", Some(initial.generation)));
    let prompt = json!({"id":"x","method":"control.prompt","params":{"generation":auto.generation,"target":"w1:p1","text":"hello","wait":{}}});
    let Action::Prompt(text, g) = decode(&prompt.to_string(), true) else {
        panic!()
    };
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v["params"].get("wait").is_none());
    assert!(auto.allows(true, v["method"].as_str().unwrap(), Some(g)));
    assert!(!auto.allows(true, "pane.send_input", Some(g)));
    let manual = switch(&lock, g, false).unwrap();
    assert!(!manual.allows(true, "agent.prompt", Some(g)));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_viewers_never_grant_remote_reads_or_input() {
        for method in [
            "workspace.list",
            "tab.get",
            "pane.read",
            "agent.read",
            "events.wait",
        ] {
            assert!(observation(false, method));
            assert!(!observation(true, method));
        }
        for tcp in [true, false] {
            assert!(observation(tcp, "session.snapshot"));
            for name in [
                "agent.prompt",
                "pane.send_input",
                "server.stop",
                "future.method",
                "pane.close",
            ] {
                assert!(!observation(tcp, name));
            }
        }
    }

    #[test]
    fn only_local_agent_reports_bypass_input_ownership() {
        for method in [
            "pane.report_agent",
            "pane.report_agent_session",
            "pane.report_metadata",
            "pane.release_agent",
            "workspace.report_metadata",
        ] {
            assert!(local_report(false, method));
            assert!(!local_report(true, method));
        }
        for method in [
            "pane.clear_agent_authority",
            "pane.send_input",
            "agent.prompt",
        ] {
            assert!(!local_report(false, method));
        }
    }

    #[test]
    fn no_transfer_during_input_or_replay_after_round_trip() {
        let lock = RwLock::new(Owner {
            automatic: false,
            generation: 1,
        });
        let input = lock.read().unwrap();
        assert_eq!(switch(&lock, 1, true), Err("control_busy"));
        drop(input);
        assert_eq!(switch(&lock, 1, true).unwrap().generation, 2);
        assert_eq!(switch(&lock, 2, true).unwrap().generation, 2);
        assert!(!switch(&lock, 2, false).unwrap().automatic);
        assert_eq!(switch(&lock, 1, true), Err("stale_control"));
        assert_eq!(switch(&lock, 2, false), Err("stale_control"));
    }
}
