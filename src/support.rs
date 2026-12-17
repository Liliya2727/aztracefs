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

use crate::{find_root, Error, Instance};

const PROBE_NAME: &str = "aztracefsSupportProbe";

/// Result of [`check_support`]. Every field is filled in as far as the probe got.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SupportReport {
    /// tracefs mount that supports instances, if found.
    pub root: Option<PathBuf>,
    /// A temporary instance could be created (this needs root).
    pub can_create_instance: bool,
    /// Requested events that are missing from the kernel.
    pub missing_events: Vec<String>,
    /// First failure, as text.
    pub error: Option<String>,
}

impl SupportReport {
    /// `true` when an instance can be created and every requested event exists.
    pub fn is_supported(&self) -> bool {
        self.root.is_some()
            && self.can_create_instance
            && self.missing_events.is_empty()
            && self.error.is_none()
    }
}

/// Check that tracefs instances can be created on this device.
///
/// Creates and removes a temporary instance. Run as root; as a normal user
/// the report says why it failed instead of returning an error.
pub fn check_support() -> SupportReport {
    check_support_for(&[])
}

/// Like [`check_support`], and also verify the given events exist
/// (for example `"binder/binder_transaction"`).
pub fn check_support_for(events: &[&str]) -> SupportReport {
    let mut report = SupportReport::default();
    match find_root() {
        Ok(root) => report.root = Some(root),
        Err(e) => {
            report.error = Some(e.to_string());
            return report;
        }
    }
    let inst = match Instance::create(PROBE_NAME) {
        Ok(i) => i,
        Err(e) => {
            report.error = Some(e.to_string());
            return report;
        }
    };
    report.can_create_instance = true;
    for name in events {
        match inst.event(name) {
            Ok(_) => {}
            Err(Error::EventMissing(_)) => report.missing_events.push((*name).to_string()),
            Err(e) => {
                report.error.get_or_insert_with(|| e.to_string());
            }
        }
    }
    drop(inst);
    report
}
