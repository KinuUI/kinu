<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/kinu-on-dark.svg">
    <img alt="Kinu" src="assets/kinu.svg" width="240">
  </picture>
</p>

# Kinu

Kinu is a UI foundation for desktop applications in Rust. It is built on [GPUI](https://github.com/zed-industries/zed), the GPU-accelerated UI framework from Zed.

This repository fixes the crate names an application depends on. The engine stays in the Kinu checkout. These packages are not on crates.io yet.

## Dependencies

```toml
gpui = { package = "kinu-gpui", version = "0.1.0" }
gpui_platform = { package = "kinu-gpui-platform", version = "0.1.0", features = ["font-kit", "x11", "wayland"] }
kinu_ui = "0.1.0"
```

The Rust import names stay `gpui`, `gpui_platform`, and `kinu_ui`.

| Package | Import | Role |
| --- | --- | --- |
| `kinu-gpui` | `gpui` | GPU UI engine |
| `kinu-gpui-platform` | `gpui_platform` | Platform entry points |
| `kinu_ui` | `kinu_ui` | Unstyled primitives |

Styled components are copied into the application as source. They are not a fourth crate.

## This repository

`kinu-gpui` and `kinu-gpui-platform` re-export the engine from a sibling checkout at `../kinu`. `install-check` depends on those two facades and on `kinu_ui` in the same checkout, and checks that the three names resolve.

Cloning this repository by itself does not build. The engine source is not in this tree.

## License

Apache-2.0. The engine keeps the Apache-2.0 terms from Zed.
