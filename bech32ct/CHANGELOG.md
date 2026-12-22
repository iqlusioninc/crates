# Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## 0.1.1 (2026-12-21)
### Added
- Add `Codec` for custom separators and optional length limits. The existing
  functions keep their 90-character limit and `1` separator ([#1424])

### Fixed
- Avoid data-dependent branches in ASCII validation and checksum processing
  on Thumb-1 and RV32 ([#1418](https://github.com/iqlusioninc/crates/pull/1418)).

[#1418]: https://github.com/iqlusioninc/crates/pull/1418
[#1424]: https://github.com/iqlusioninc/crates/pull/1424

## 0.1.0 (2026-10-05)
Initial release
