# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-17

### Added
- `Instance`: private tracefs instance, removed on drop.
- `Event`: `require_fields`, `set_filter`, `set_filter_any`, `enable`, `disable`.
- `PipeReader`: non-blocking `trace_pipe` reader that yields whole lines.
- `parse_line` / `TraceLine`: tolerant `key=value` parser.
- `check_support` / `check_support_for` / `SupportReport`.
- Optional `log` and `serde` features.
- Examples: `basic`, `fps`, `jank`, `check_support`.
