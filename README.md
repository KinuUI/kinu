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

Edit the named variant and size branches in the installed `button.rs` to customize its presentation. Colors come from the application-owned `theme.toml`; per-button GPUI style methods override the component defaults. Each installation contains only the selected style.

Button presentation applies common styles, variant styles, size styles, state decoration, and finally per-instance overrides, in that order.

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

## Shared UI in a Cargo workspace

Create a shared UI library and connect an application to it:

```sh
cargo run -p kinu_cli -- init --project /path/to/workspace/apps/desktop --shared-ui crates/ui --sdk-version 0.1.1
cargo run -p kinu_cli -- add button --project /path/to/workspace/apps/desktop
```

`--shared-ui` is relative to the Cargo workspace root. The CLI creates the library, registers its workspace membership, and adds the application's path dependency. Use `--ui-package` to choose a package name other than `ui`.

The application's `kinu.toml` points to the shared library. The library's own `kinu.toml` controls the SDK, style, theme, and generated modules. Subsequent `add` and `diff` commands from the application target that library. Import installed components with `use ui::button::Button` and initialize its theme with `ui::theme::install(cx)`.

An application that already owns generated UI must move its UI files and configuration to the shared library before connecting it. The CLI preserves existing code and rejects conflicting configurations.
