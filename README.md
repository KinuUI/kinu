<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/kinu-on-dark.svg">
    <img alt="Kinu" src="assets/kinu.svg" width="240">
  </picture>
</p>

# Kinu

Kinu is a UI foundation for desktop applications in Rust, built on [GPUI](https://github.com/zed-industries/zed) from Zed Industries.

The workspace contains the rendering engine, platform backends, unstyled primitives, a component registry, a CLI, and a gallery.

## Dependencies

Applications can use the source repository directly:

```toml
gpui = { package = "kinu-gpui", git = "https://github.com/KinuUI/kinu" }
gpui_platform = { package = "kinu-gpui-platform", git = "https://github.com/KinuUI/kinu", features = ["font-kit"] }
kinu_ui = { git = "https://github.com/KinuUI/kinu" }
```

Enable `x11` and/or `wayland` on `gpui_platform` when selecting Linux backends.

| Package | Rust import | Role |
| --- | --- | --- |
| `kinu-gpui` | `gpui` | Rendering and UI engine |
| `kinu-gpui-platform` | `gpui_platform` | Platform entry points |
| `kinu_ui` | `kinu_ui` | Unstyled behavior primitives |

Styled components and theme files are copied into the application as editable source. Their behavior is provided by `kinu_ui`.

## Build from source

Use Rust 1.98.1. On macOS, install Xcode and the Metal toolchain.

```sh
cargo check -p kinu-install-check
cargo run -p kinu_gallery
```

## Upstream and license

[UPSTREAM](UPSTREAM) records the Zed revision used by the engine. GPUI-derived code is distributed under [Apache-2.0](LICENSE-APACHE). The primitives also contain work adapted from Base UI under its [MIT license](LICENSE-BASE-UI-MIT).
