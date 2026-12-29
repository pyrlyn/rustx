---
title: Status
release_status: stable
release_tag: v0.1.0
tags:
  - status
---

# Status

Latest stable release: [rustx v0.1.0](https://github.com/pyrlyn/rustx/releases/tag/v0.1.0) (October 18, 2026).

## Installation

rustx v0.1.0 is not published to crates.io: the names `rustx`, `rustx-core` and `rustx-macros`
are taken there by other projects, and the release has no binary assets. Use the tagged source
from GitHub as a Git dependency:

```toml
[dependencies]
rustx = { git = "https://github.com/pyrlyn/rustx", tag = "v0.1.0" }

# Only for .rustx files desugared by build.rs:
[build-dependencies]
rustx-build = { git = "https://github.com/pyrlyn/rustx", tag = "v0.1.0" }
```

The `rustx-cli` command-line tool (`expand`, `fmt`, `sugar`) is built from the same tag:

```sh
cargo install --git https://github.com/pyrlyn/rustx --tag v0.1.0 rustx-cli
```

See the [user guide](guide/README.md).
