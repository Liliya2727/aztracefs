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
use std::path::PathBuf;

use crate::{Error, Result};

const CANDIDATES: [&str; 2] = ["/sys/kernel/tracing", "/sys/kernel/debug/tracing"];

/// Locate the tracefs mount that supports private instances.
pub fn find_root() -> Result<PathBuf> {
    let mut mounted = None;
    for c in CANDIDATES {
        let p = PathBuf::from(c);
        if p.join("instances").is_dir() {
            return Ok(p);
        }
        if p.join("trace_pipe").exists() {
            mounted = Some(p);
        }
    }
    match mounted {
        Some(p) => Err(Error::NoInstances(p)),
        None => Err(Error::NotMounted),
    }
}
