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
use std::fmt;
use std::io;
use std::path::PathBuf;

/// Crate-wide result type.
pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong while talking to tracefs.
#[derive(Debug)]
pub enum Error {
    /// No tracefs mount found.
    NotMounted,
    /// tracefs is mounted but has no `instances/` directory.
    NoInstances(PathBuf),
    /// The event directory does not exist (tracepoint not compiled in).
    EventMissing(String),
    /// The event format lacks a required field.
    FieldMissing(String),
    /// An I/O error with the path involved.
    Io {
        /// File that was being accessed.
        path: PathBuf,
        /// Underlying OS error.
        source: io::Error,
    },
}

impl Error {
    pub(crate) fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Error::Io {
            path: path.into(),
            source,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotMounted => write!(f, "tracefs is not mounted"),
            Error::NoInstances(p) => write!(f, "{} has no instances/ directory", p.display()),
            Error::EventMissing(e) => write!(f, "tracepoint {e} is unavailable"),
            Error::FieldMissing(x) => write!(f, "event format lacks field {x}"),
            Error::Io { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}
