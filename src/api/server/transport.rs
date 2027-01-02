// Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
// SPDX-License-Identifier: BSD-3-Clause

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use crate::ipc::{self, LocalStream, LocalStreamRead};
use interprocess::local_socket::traits::Stream as _;

/// Both transports enter the same JSON, subscription and wait handlers.
pub(crate) trait ApiStream: Write {
    fn is_tcp(&self) -> bool {
        false
    }
    fn peer_description(&self) -> Option<String>;
    fn polling(&mut self, enabled: bool) -> io::Result<()>;
    fn poll_read(&mut self, byte: &mut [u8]) -> io::Result<LocalStreamRead>;
    fn peer_closed(&mut self) -> io::Result<bool>;
    fn write_deadline(&self, timeout: Duration) -> io::Result<()>;
}

impl ApiStream for LocalStream {
    fn peer_description(&self) -> Option<String> {
        crate::platform::local_stream_peer_description(self)
    }
    fn polling(&mut self, enabled: bool) -> io::Result<()> {
        ipc::set_local_stream_polling(self, enabled)
    }
    fn poll_read(&mut self, byte: &mut [u8]) -> io::Result<LocalStreamRead> {
        ipc::poll_local_stream_read(self, byte)
    }
    fn peer_closed(&mut self) -> io::Result<bool> {
        ipc::local_stream_peer_closed(self)
    }
    fn write_deadline(&self, timeout: Duration) -> io::Result<()> {
        self.set_send_timeout(Some(timeout))
    }
}

impl ApiStream for TcpStream {
    fn is_tcp(&self) -> bool {
        true
    }
    fn peer_description(&self) -> Option<String> {
        self.peer_addr().ok().map(|addr| format!("tcp {addr}"))
    }
    fn polling(&mut self, enabled: bool) -> io::Result<()> {
        self.set_nonblocking(enabled)
    }
    fn poll_read(&mut self, byte: &mut [u8]) -> io::Result<LocalStreamRead> {
        match self.read(byte) {
            Ok(0) => Ok(LocalStreamRead::Closed),
            Ok(_) => Ok(LocalStreamRead::Data),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(LocalStreamRead::Pending),
            Err(e) => Err(e),
        }
    }
    fn peer_closed(&mut self) -> io::Result<bool> {
        self.set_nonblocking(true)?;
        let result = self.peek(&mut [0]);
        self.set_nonblocking(false)?;
        match result {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(false),
            Err(e) if ipc::is_connection_closed_error(&e) => Ok(true),
            Err(e) => Err(e),
            // One request per connection. Extra input is a protocol violation.
            Ok(_) => Ok(true),
        }
    }
    fn write_deadline(&self, timeout: Duration) -> io::Result<()> {
        self.set_write_timeout(Some(timeout))
    }
}
