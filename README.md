# kinu

Kinu を配布するときのクレート名を固定するハブです。

アプリケーションが書く依存は3つです。

```toml
gpui = { package = "kinu-gpui", version = "0.1.0" }
gpui_platform = { package = "kinu-gpui-platform", version = "0.1.0", features = ["font-kit", "x11", "wayland"] }
kinu_ui = "0.1.0"
```

`kinu-gpui` と `kinu-gpui-platform` は、隣のエンジンチェックアウト `../kinu` にある `gpui` と `gpui_platform` を再公開します。Rust の import 名は `gpui` と `gpui_platform` のままです。`kinu_ui` は同じチェックアウトのプリミティブです。

このリポジトリ単体ではビルドできません。エンジンのソースはまだ `../kinu` にあり、crates.io には出ていません。
