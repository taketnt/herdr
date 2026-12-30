//! Loopback TCP in place of Unix sockets, for hosts where those are unavailable.
//!
//! `HERDR_IPC=tcp` makes a listener bind `127.0.0.1` and write its address where
//! the socket file would be. Connecting reads that file, so clients need no
//! setting. There is no authentication: any local process can connect.
//!
//! The connected descriptor is carried in the ordinary stream type, whose reads,
//! writes, polling and shutdown work the same on a TCP socket.

use std::fs;
use std::io::{self, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::fd::OwnedFd;
use std::os::unix::fs::OpenOptionsExt as _;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use interprocess::local_socket::traits::Listener as _;
use interprocess::local_socket::ListenerNonblockingMode;

use super::LocalStream;

const ENV_VAR: &str = "HERDR_IPC";
const PREFIX: &str = "herdr-tcp ";

pub(crate) fn enabled() -> bool {
    std::env::var_os(ENV_VAR).is_some_and(|value| value == "tcp")
}

fn local_stream(stream: TcpStream) -> io::Result<LocalStream> {
    stream.set_nodelay(true)?;
    Ok(LocalStream::UdSocket(
        UnixStream::from(OwnedFd::from(stream)).into(),
    ))
}

/// The address an endpoint file names, or `None` if `path` is not one.
fn endpoint(path: &Path) -> Option<SocketAddr> {
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(64)
        .read_to_string(&mut text)
        .ok()?;
    let address: SocketAddr = text.strip_prefix(PREFIX)?.trim().parse().ok()?;
    // A file must never redirect the client off this host.
    address.ip().is_loopback().then_some(address)
}

pub(super) fn connect(path: &Path, timeout: Option<Duration>) -> Option<io::Result<LocalStream>> {
    let address = endpoint(path)?;
    let stream = match timeout {
        Some(timeout) => TcpStream::connect_timeout(&address, timeout),
        None => TcpStream::connect(address),
    };
    Some(stream.and_then(local_stream))
}

pub(super) fn bind(path: &Path) -> io::Result<TcpListener> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    publish(path, listener.local_addr()?)?;
    Ok(listener)
}

/// Writes the file whole, failing like a socket bind if the path is taken.
fn publish(path: &Path, address: SocketAddr) -> io::Result<()> {
    let mut staged = path.as_os_str().to_owned();
    staged.push(format!(".{}", std::process::id()));
    let staged = std::path::PathBuf::from(staged);
    let mut file = fs::File::options()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&staged)?;
    writeln!(file, "{PREFIX}{address}")?;
    let linked = fs::hard_link(&staged, path).map_err(|err| match err.kind() {
        io::ErrorKind::AlreadyExists => io::ErrorKind::AddrInUse.into(),
        _ => err,
    });
    let removed = fs::remove_file(&staged);
    linked.and(removed)
}

pub(crate) enum LocalListener {
    Unix(interprocess::local_socket::Listener),
    Tcp(TcpListener),
}

impl LocalListener {
    pub(crate) fn accept(&self) -> io::Result<LocalStream> {
        match self {
            Self::Unix(listener) => listener.accept(),
            Self::Tcp(listener) => {
                let (stream, _) = listener.accept()?;
                // BSD accept inherits the listener's nonblocking flag.
                stream.set_nonblocking(false)?;
                local_stream(stream)
            }
        }
    }

    pub(crate) fn set_nonblocking(&self, mode: ListenerNonblockingMode) -> io::Result<()> {
        match self {
            Self::Unix(listener) => listener.set_nonblocking(mode),
            Self::Tcp(listener) => listener.set_nonblocking(matches!(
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

    #[test]
    fn endpoint_file_carries_a_connection_and_refuses_reuse() {
        let dir = std::env::temp_dir().join(format!("herdr-tcp-ipc-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("herdr.sock");

        let listener = LocalListener::Tcp(bind(&path).unwrap());
        assert_eq!(bind(&path).unwrap_err().kind(), io::ErrorKind::AddrInUse);
        let mut client = connect(&path, None).unwrap().unwrap();
        let mut server = listener.accept().unwrap();
        client.write_all(b"ping").unwrap();
        let mut bytes = [0; 4];
        server.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"ping");

        drop(listener);
        let refused = connect(&path, None).unwrap().unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::ConnectionRefused);

        fs::write(&path, "herdr-tcp 192.0.2.1:9\n").unwrap();
        assert!(connect(&path, None).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
}
