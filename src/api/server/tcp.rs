// Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
// SPDX-License-Identifier: BSD-3-Clause

//! Opt-in, API-only TCP transport for a supervising process.
use super::*;
use sha2::{Digest, Sha256};
use std::io::{IsTerminal, Read};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::thread;

const MAX_CONNECTIONS: usize = 64;
const AUTH_TIMEOUT: Duration = Duration::from_secs(3);

pub(crate) struct TcpServer {
    running: Arc<AtomicBool>,
    pub(crate) address: SocketAddr,
    _lock: std::fs::File,
}

impl Drop for TcpServer {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
    }
}

fn token_digest(mut reader: impl Read) -> io::Result<[u8; 32]> {
    let mut token = [0; 65];
    reader.read_exact(&mut token)?;
    if token[64] != b'\n' || !token[..64].iter().all(u8::is_ascii_hexdigit) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a 64-digit hex token and LF",
        ));
    }
    Ok(Sha256::digest(token).into())
}

fn authenticate(stream: &mut TcpStream, digest: &[u8; 32]) -> io::Result<bool> {
    // Bound the entire preface, including clients that drip one byte at a time.
    let deadline = Instant::now() + AUTH_TIMEOUT;
    let mut bytes = [0; 65];
    let mut rest = bytes.as_mut_slice();
    while !rest.is_empty() {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            return Ok(false);
        };
        stream.set_read_timeout(Some(left))?;
        let n = stream.read(rest)?;
        if n == 0 {
            return Ok(false);
        }
        rest = &mut rest[n..];
    }
    stream.set_read_timeout(None)?;
    Ok(token_digest(&bytes[..])? == *digest)
}

pub(crate) fn start(
    listen: SocketAddr,
    api_tx: ApiRequestSender,
    hub: EventHub,
    stop: ServerStop,
) -> io::Result<TcpServer> {
    if io::stdin().is_terminal() {
        return Err(io::Error::other(
            "pass a random TCP token through a private stdin pipe",
        ));
    }
    let dir = crate::session::data_dir();
    std::fs::create_dir_all(&dir)?;
    let lock = std::fs::File::options()
        .create(true)
        .append(true)
        .open(dir.join("tcp.lock"))?;
    lock.try_lock().map_err(io::Error::from)?;
    let digest = token_digest(io::stdin().lock())?;
    let listener = TcpListener::bind(listen)?;
    let address = listener.local_addr()?;
    listener.set_nonblocking(true)?;
    let running = Arc::new(AtomicBool::new(true));
    let active = running.clone();
    let mut capabilities = default_capabilities();
    if let Some(c) = &mut capabilities {
        c.endpoint_protocol_generation = None;
        c.surface_interest = false;
        c.health_check = false;
        c.live_handoff = false;
        c.detached_server_daemon = false;
    }
    crate::thread_spawn::spawn_named("herdr-tcp-api", move || {
        let slots = Arc::new(());
        while active.load(Ordering::Acquire) && !stop.is_requested() {
            if Arc::strong_count(&slots) > MAX_CONNECTIONS {
                thread::sleep(ACCEPT_ERROR_BACKOFF);
                continue;
            }
            let (mut stream, _) = match listener.accept() {
                Ok(pair) => pair,
                Err(e) => {
                    if e.kind() != io::ErrorKind::WouldBlock {
                        warn!(%e, "TCP accept failed");
                    }
                    thread::sleep(Duration::from_millis(10));
                    continue;
                }
            };
            let slot = slots.clone();
            let (tx, hub, stop, active, caps) = (
                api_tx.clone(),
                hub.clone(),
                stop.clone(),
                active.clone(),
                capabilities.clone(),
            );
            spawn_connection_handler(move || {
                let _slot = slot;
                if stream.set_nonblocking(false).is_err()
                    || !matches!(authenticate(&mut stream, &digest), Ok(true))
                    || !active.load(Ordering::Acquire)
                    || stop.is_requested()
                {
                    return;
                }
                if let Err(err) = handle_connection_with_stop(
                    stream,
                    &tx,
                    &hub,
                    &active,
                    caps,
                    Some(&stop),
                    #[cfg(unix)]
                    None,
                ) {
                    debug!(%err, "TCP API connection ended");
                }
            });
        }
    })?;
    Ok(TcpServer {
        running,
        address,
        _lock: lock,
    })
}
