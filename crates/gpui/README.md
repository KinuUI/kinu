# Kinu GPUI

Kinu's GPUI engine is derived from Zed's GPU-accelerated UI framework.

Application dependencies and platform setup are described in the [workspace guide](../../README.md). Use the Kinu package family together so the engine, platform backend, and primitives share the same Rust types.

The published engine package is named `kinu-gpui`; its Rust import name is `gpui`.

```rust
use gpui::{App, Window};
```

See [Apache-2.0](LICENSE-APACHE) for the license and [UPSTREAM](../../UPSTREAM) for the imported Zed revision.
