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
//! Report the support status of this device as JSON-ish text.
//!
//! Usage (root): `cargo run --example check_support`

use aztracefs::check_support_for;

fn main() {
    let report = check_support_for(&["binder/binder_transaction"]);
    println!("{report:#?}");
    println!("supported: {}", report.is_supported());
    if !report.is_supported() {
        std::process::exit(1);
    }
}
