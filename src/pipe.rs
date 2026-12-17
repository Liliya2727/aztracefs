// Copyright (C) 2026 Zexshia
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.
//
use std::ffi::CString;
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use crate::logging::{log_trace, log_warn};
use crate::{Error, Result};

const MAX_PENDING: usize = 64 * 1024;

/// Non-blocking `trace_pipe` reader that splits data into lines.
#[derive(Debug)]
pub struct PipeReader {
    file: File,
    pending: Vec<u8>,
}

impl PipeReader {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        let c = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| Error::io(path, io::Error::from(io::ErrorKind::InvalidInput)))?;
        // SAFETY: `c` is a valid NUL-terminated path; fd is checked below.
        let fd = unsafe {
            libc::open(
                c.as_ptr(),
                libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(Error::io(path, io::Error::last_os_error()));
        }
        // SAFETY: `fd` is a fresh descriptor owned only by this File.
        let file = unsafe { File::from_raw_fd(fd) };
        Ok(Self {
            file,
            pending: Vec::new(),
        })
    }

    /// Wait up to `timeout_ms` for data and append complete lines to `out`.
    /// Returns the number of lines added. A timeout yields `Ok(0)`.
    pub fn read_lines(&mut self, timeout_ms: i32, out: &mut Vec<String>) -> Result<usize> {
        let mut pfd = libc::pollfd {
            fd: self.file.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd with a bounded timeout.
        let rc = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        let path = Path::new("trace_pipe");
        if rc < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                return Ok(0);
            }
            return Err(Error::io(path, e));
        }
        if rc == 0 {
            return Ok(0);
        }
        if pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            return Err(Error::io(path, io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        let mut buf = [0u8; 4096];
        let n = match self.file.read(&mut buf) {
            Ok(0) => {
                return Err(Error::io(
                    path,
                    io::Error::from(io::ErrorKind::UnexpectedEof),
                ))
            }
            Ok(n) => n,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                return Ok(0)
            }
            Err(e) => return Err(Error::io(path, e)),
        };
        log_trace!("read {n} bytes from trace_pipe");
        self.pending.extend_from_slice(&buf[..n]);
        let mut added = 0;
        while let Some(pos) = self.pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=pos).collect();
            let text = String::from_utf8_lossy(&line).trim_end().to_string();
            if !text.is_empty() {
                out.push(text);
                added += 1;
            }
        }
        if self.pending.len() > MAX_PENDING {
            log_warn!("dropping {} bytes without a newline", self.pending.len());
            self.pending.clear();
        }
        Ok(added)
    }
}
