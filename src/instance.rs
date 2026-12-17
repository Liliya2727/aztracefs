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
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use crate::logging::{log_debug, log_warn};
use crate::{find_root, Error, Event, PipeReader, Result};

/// A private tracefs instance (`instances/<name>`), removed on drop.
#[derive(Debug)]
pub struct Instance {
    dir: PathBuf,
}

impl Instance {
    /// Create `instances/<name>`, first cleaning up a leftover from a crash.
    pub fn create(name: &str) -> Result<Self> {
        let dir = find_root()?.join("instances").join(name);
        if dir.exists() {
            log_warn!("removing leftover instance {}", dir.display());
            let _ = fs::write(dir.join("events/enable"), "0");
            let _ = fs::remove_dir(&dir);
        }
        fs::create_dir(&dir).map_err(|e| Error::io(&dir, e))?;
        log_debug!("created instance {}", dir.display());
        Ok(Self { dir })
    }

    /// Absolute path of the instance directory.
    pub fn path(&self) -> &Path {
        &self.dir
    }

    /// Per-CPU ring size in KB.
    pub fn set_buffer_kb(&self, kb: u32) -> Result<()> {
        let p = self.dir.join("buffer_size_kb");
        fs::write(&p, kb.to_string()).map_err(|e| Error::io(p, e))
    }

    /// Best-effort clear of records already in the ring.
    pub fn clear(&self) {
        let _ = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(self.dir.join("trace"));
    }

    /// Open `events/<group>/<name>`, e.g. `"binder/binder_transaction"`.
    pub fn event(&self, name: &str) -> Result<Event> {
        Event::open(self.dir.join("events").join(name), name)
    }

    /// Open `trace_pipe` non-blocking. Open it before enabling events.
    pub fn open_pipe(&self) -> Result<PipeReader> {
        PipeReader::open(&self.dir.join("trace_pipe"))
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        log_debug!("removing instance {}", self.dir.display());
        let _ = fs::write(self.dir.join("events/enable"), "0");
        let _ = fs::remove_dir(&self.dir);
    }
}
