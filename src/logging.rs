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
//! Feature-gated logging. With the `log` feature the macros forward to the
//! `log` facade (target `aztracefs`); without it they compile to nothing.

macro_rules! log_trace {
    ($($t:tt)*) => {{
        #[cfg(feature = "log")]
        ::log::trace!(target: "aztracefs", $($t)*);
        #[cfg(not(feature = "log"))]
        { let _ = format_args!($($t)*); }
    }};
}

macro_rules! log_debug {
    ($($t:tt)*) => {{
        #[cfg(feature = "log")]
        ::log::debug!(target: "aztracefs", $($t)*);
        #[cfg(not(feature = "log"))]
        { let _ = format_args!($($t)*); }
    }};
}

macro_rules! log_warn {
    ($($t:tt)*) => {{
        #[cfg(feature = "log")]
        ::log::warn!(target: "aztracefs", $($t)*);
        #[cfg(not(feature = "log"))]
        { let _ = format_args!($($t)*); }
    }};
}

pub(crate) use {log_debug, log_trace, log_warn};
