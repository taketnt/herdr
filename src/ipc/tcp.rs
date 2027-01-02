// Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
// SPDX-License-Identifier: BSD-3-Clause

//! Loopback TCP in place of Unix sockets, for hosts where those are unavailable.
//!
//! A listener binds `127.0.0.1` instead when `HERDR_IPC=tcp` is set or the Unix
//! socket cannot be created, and writes its address and a token where the socket
//! file would be. Connecting reads that file, so clients need no setting. The
//! token keeps out processes that cannot read the file.
//!
//! The connected descriptor is carried in the ordinary stream type, whose reads,
//! writes, polling and shutdown work the same on a TCP socket.

use std::fs;
use std::io::{self, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::fd::OwnedFd;
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use interprocess::local_socket::traits::Listener as _;
use interprocess::local_socket::ListenerNonblockingMode;

use super::LocalStream;

const ENV_VAR: &str = "HERDR_IPC";
const PREFIX: &str = "herdr-tcp ";
const TOKEN_BYTES: usize = 16;
/// Clients send the token as soon as they connect; this bounds a silent peer.
const TOKEN_TIMEOUT: Duration = Duration::from_millis(200);

pub(crate) fn enabled() -> bool {
    std::env::var_os(ENV_VAR).is_some_and(|value| value == "tcp")
}

fn local_stream(stream: TcpStream) -> io::Result<LocalStream> {
    stream.set_nodelay(true)?;
    Ok(LocalStream::UdSocket(
        UnixStream::from(OwnedFd::from(stream)).into(),
    ))
}

struct Endpoint {
    address: SocketAddr,
    token: String,
}

/// What an endpoint file names, or `None` if `path` is not one.
fn endpoint(path: &Path) -> Option<io::Result<Endpoint>> {
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let owner = file.metadata().ok()?.uid();
    let mut text = String::new();
    file.take(128).read_to_string(&mut text).ok()?;
    let (address, token) = text.strip_prefix(PREFIX)?.trim().split_once(' ')?;
    let address: SocketAddr = address.parse().ok()?;
    // A file must never redirect the client off this host.
    if !address.ip().is_loopback() {
        return None;
    }
    // Someone else's file could point at their listener and collect what we send.
    // SAFETY: geteuid has no preconditions and cannot fail.
    if owner != unsafe { libc::geteuid() } {
        return Some(Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "herdr endpoint file belongs to another user",
        )));
    }
    Some(Ok(Endpoint {
        address,
        token: token.to_owned(),
    }))
}

pub(super) fn connect(path: &Path, timeout: Option<Duration>) -> Option<io::Result<LocalStream>> {
    Some(endpoint(path)?.and_then(|endpoint| {
        let mut stream = match timeout {
            Some(timeout) => TcpStream::connect_timeout(&endpoint.address, timeout),
            None => TcpStream::connect(endpoint.address),
        }?;
        stream.write_all(format!("{}\n", endpoint.token).as_bytes())?;
        local_stream(stream)
    }))
}

pub(super) fn bind(path: &Path) -> io::Result<TcpEndpoint> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let token = new_token()?;
    publish(path, listener.local_addr()?, &token)?;
    Ok(TcpEndpoint { listener, token })
}

fn new_token() -> io::Result<String> {
    let mut bytes = [0; TOKEN_BYTES];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Creates a new owner-only file, never writing into one that is already there.
fn create_private(path: &Path, contents: &str) -> io::Result<()> {
    fs::File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?
        .write_all(contents.as_bytes())
}

/// Writes the file whole, failing like a socket bind if the path is taken.
fn publish(path: &Path, address: SocketAddr, token: &str) -> io::Result<()> {
    let contents = format!("{PREFIX}{address} {token}\n");
    let mut staged = path.as_os_str().to_owned();
    staged.push(format!(".{}", std::process::id()));
    let staged = PathBuf::from(staged);
    match fs::remove_file(&staged) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
        _ => {}
    }
    create_private(&staged, &contents)?;
    let linked = match fs::hard_link(&staged, path) {
        Err(err) if err.kind() != io::ErrorKind::AlreadyExists => {
            // Some filesystems have no hard links; write the path directly.
            create_private(path, &contents)
        }
        linked => linked,
    }
    .map_err(|err| match err.kind() {
        io::ErrorKind::AlreadyExists => io::ErrorKind::AddrInUse.into(),
        _ => err,
    });
    let removed = fs::remove_file(&staged);
    linked.and(removed)
}

pub(crate) struct TcpEndpoint {
    listener: TcpListener,
    token: String,
}

impl TcpEndpoint {
    fn accept(&self) -> io::Result<LocalStream> {
        loop {
            let (mut stream, _) = self.listener.accept()?;
            // BSD accept inherits the listener's nonblocking flag.
            stream.set_nonblocking(false)?;
            // A rejected peer must not surface as a listener failure.
            if self.authenticate(&mut stream).is_ok() {
                return local_stream(stream);
            }
            tracing::debug!("rejected a tcp ipc connection without the endpoint token");
        }
    }

    fn authenticate(&self, stream: &mut TcpStream) -> io::Result<()> {
        let expected = format!("{}\n", self.token);
        let mut received = vec![0; expected.len()];
        stream.set_read_timeout(Some(TOKEN_TIMEOUT))?;
        stream.read_exact(&mut received)?;
        stream.set_read_timeout(None)?;
        if received != expected.as_bytes() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }
}

pub(crate) enum LocalListener {
    Unix(interprocess::local_socket::Listener),
    Tcp(TcpEndpoint),
}

impl LocalListener {
    pub(crate) fn is_tcp(&self) -> bool {
        matches!(self, Self::Tcp(_))
    }

    pub(crate) fn accept(&self) -> io::Result<LocalStream> {
        match self {
            Self::Unix(listener) => listener.accept(),
            Self::Tcp(endpoint) => endpoint.accept(),
        }
    }

    pub(crate) fn set_nonblocking(&self, mode: ListenerNonblockingMode) -> io::Result<()> {
        match self {
            Self::Unix(listener) => listener.set_nonblocking(mode),
            Self::Tcp(endpoint) => endpoint.listener.set_nonblocking(matches!(
                mode,
                ListenerNonblockingMode::Accept | ListenerNonblockingMode::Both
            )),
        }
    }

    pub(crate) fn incoming(&self) -> impl Iterator<Item = io::Result<LocalStream>> + '_ {
        std::iter::from_fn(move || Some(self.accept()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("herdr-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn endpoint_file_carries_a_connection_and_refuses_reuse() {
        let dir = test_dir("tcp-ipc");
        let path = dir.join("herdr.sock");

        let listener = LocalListener::Tcp(bind(&path).unwrap());
        assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
        assert_eq!(
            bind(&path).map(|_| ()).unwrap_err().kind(),
            io::ErrorKind::AddrInUse
        );
        let mut client = connect(&path, None).unwrap().unwrap();
        let mut server = listener.accept().unwrap();
        client.write_all(b"ping").unwrap();
        let mut bytes = [0; 4];
        server.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"ping");

        drop(listener);
        let refused = connect(&path, None).unwrap().unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::ConnectionRefused);

        fs::write(&path, "herdr-tcp 192.0.2.1:9 token\n").unwrap();
        assert!(connect(&path, None).is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn listener_skips_peers_without_the_token() {
        let dir = test_dir("tcp-ipc-token");
        let path = dir.join("herdr.sock");
        let listener = LocalListener::Tcp(bind(&path).unwrap());
        let address = endpoint(&path).unwrap().unwrap().address;

        let mut intruder = TcpStream::connect(address).unwrap();
        intruder
            .write_all(format!("{}\n", "0".repeat(TOKEN_BYTES * 2)).as_bytes())
            .unwrap();
        let _silent = TcpStream::connect(address).unwrap();
        let mut client = connect(&path, None).unwrap().unwrap();

        let mut server = listener.accept().unwrap();
        client.write_all(b"ping").unwrap();
        let mut bytes = [0; 4];
        server.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"ping");
        assert!(matches!(intruder.read(&mut bytes), Ok(0) | Err(_)));
        fs::remove_dir_all(dir).unwrap();
    }
}
