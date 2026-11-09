<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/kinu-on-dark.svg">
    <img alt="Kinu" src="assets/kinu.svg" width="240">
  </picture>
</p>

# Kinu

Kinu is a native Rust UI foundation built on [GPUI](https://github.com/zed-industries/zed) from Zed Industries, with unstyled primitives and editable styled components.

- **Engine:** rendering, input, accessibility, and desktop platform backends.
- **Primitives:** unstyled interaction and state behavior provided by `kinu_ui`.
- **Components:** styled Rust source and theme files copied into your application for customization.

The workspace also includes the component registry, CLI, and gallery.

## Dependencies

Add the published Kinu packages to your application:

```toml
gpui = { package = "kinu-gpui", version = "=0.1.1" }
gpui_platform = { package = "kinu-gpui-platform", version = "=0.1.1", features = ["font-kit"] }
kinu_ui = "=0.1.1"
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

Install editable components into an existing Rust application:

```sh
cargo run -p kinu_cli -- init --project /path/to/app --sdk-version 0.1.1
cargo run -p kinu_cli -- add button --project /path/to/app
```

## Upstream and license

[UPSTREAM](UPSTREAM) records the Zed revision used by the engine. GPUI-derived code is distributed under [Apache-2.0](LICENSE-APACHE). The primitives also contain work adapted from Base UI under its [MIT license](LICENSE-BASE-UI-MIT).
