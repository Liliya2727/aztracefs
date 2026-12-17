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
use std::fs;
use std::path::PathBuf;

use crate::logging::log_debug;
use crate::{Error, Result};

/// One tracepoint inside an [`Instance`](crate::Instance).
#[derive(Debug)]
pub struct Event {
    dir: PathBuf,
    name: String,
}

impl Event {
    pub(crate) fn open(dir: PathBuf, name: &str) -> Result<Self> {
        if !dir.join("format").is_file() {
            return Err(Error::EventMissing(name.to_string()));
        }
        Ok(Self {
            dir,
            name: name.to_string(),
        })
    }

    /// Event name as passed to [`Instance::event`](crate::Instance::event).
    pub fn name(&self) -> &str {
        &self.name
    }

    fn write(&self, file: &str, text: &str) -> Result<()> {
        let p = self.dir.join(file);
        fs::write(&p, text).map_err(|e| Error::io(p, e))
    }

    /// Raw contents of the `format` file.
    pub fn format(&self) -> Result<String> {
        let p = self.dir.join("format");
        fs::read_to_string(&p).map_err(|e| Error::io(p, e))
    }

    /// Fail with [`Error::FieldMissing`] unless every field is in `format`.
    pub fn require_fields(&self, fields: &[&str]) -> Result<()> {
        let format = self.format()?;
        for f in fields {
            if !format.contains(&format!(" {f};")) {
                return Err(Error::FieldMissing((*f).to_string()));
            }
        }
        Ok(())
    }

    /// Set the in-kernel filter. The event is disabled first because kernels
    /// refuse filter changes while it is on; call [`enable`](Self::enable) after.
    pub fn set_filter(&self, expr: &str) -> Result<()> {
        self.disable()?;
        log_debug!("{}: filter `{expr}`", self.name);
        self.write("filter", &format!("{expr}\n"))
    }

    /// Try each filter in order and return the index of the first accepted one.
    /// Useful when a parser rejects a term (e.g. bitwise `&`).
    pub fn set_filter_any(&self, exprs: &[&str]) -> Result<usize> {
        let mut last = None;
        for (i, e) in exprs.iter().enumerate() {
            match self.set_filter(e) {
                Ok(()) => return Ok(i),
                Err(err) => last = Some(err),
            }
        }
        Err(last.unwrap_or_else(|| Error::FieldMissing("filter".to_string())))
    }

    /// Remove the filter so every record of the event is delivered.
    pub fn clear_filter(&self) -> Result<()> {
        self.disable()?;
        self.write("filter", "0\n")
    }

    /// Start emitting records into the instance pipe.
    pub fn enable(&self) -> Result<()> {
        self.write("enable", "1")
    }

    /// Stop emitting records.
    pub fn disable(&self) -> Result<()> {
        self.write("enable", "0")
    }
}
