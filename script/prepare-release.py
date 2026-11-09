#!/usr/bin/env python3
"""Generate registry-ready Kinu packages while preserving development crate names."""
import json
import shutil
import textwrap
import argparse
import subprocess
import tomllib
import hashlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONFIG = tomllib.loads((ROOT / "release.toml").read_text())
META = json.loads(subprocess.check_output(["cargo", "metadata", "--offline", "--locked", "--no-deps", "--format-version", "1"], cwd=ROOT, text=True))
VERSION = CONFIG["version"]
REPOSITORY = CONFIG["repository"]

PACKAGES = CONFIG["packages"]
SNAPSHOT_PACKAGES = CONFIG["snapshot_dependencies"]
SNAPSHOT_VERSION = CONFIG["snapshot_version"]
EXISTING_DEPENDENCIES = CONFIG["existing_dependencies"]
RUST_LINTS = (ROOT / "Cargo.toml").read_text().split("[workspace.lints.rust]\n", 1)[1].split("\n[", 1)[0]

DESCRIPTIONS = {
    "gpui": "Kinu's GPUI fork.",
    "gpui_platform": "Platform entry points for Kinu's GPUI fork.",
    "kinu_ui": "Unstyled UI primitives for Kinu.",
}


def pkgs():
    return {p["name"]: p for p in META["packages"] if p["source"] is None}


def internal_deps(package):
    names = []
    for dep in package["dependencies"]:
        if dep["kind"] == "dev" or dep["name"] not in PACKAGES:
            continue
        names.append(dep["name"])
    return names


def order(all_pkgs):
    pending = set(PACKAGES)
    done = []
    while pending:
        ready = sorted(
            name
            for name in pending
            if all(dep not in pending for dep in internal_deps(all_pkgs[name]))
        )
        if not ready:
            raise SystemExit(f"cycle in {sorted(pending)}")
        done.extend(ready)
        pending.difference_update(ready)
    return done


def toml_string(value):
    return json.dumps(value, ensure_ascii=False)


def dep_table(dep, stage_dirs):
    key = dep["rename"] or dep["name"]
    fields = []
    if dep["name"] in PACKAGES:
        fields.append(f'package = "{PACKAGES[dep["name"]]}"')
        fields.append(f'version = "={VERSION}"')
        fields.append(f'path = "{stage_dirs[dep["name"]]}"')
    elif dep["name"] in EXISTING_DEPENDENCIES:
        existing = EXISTING_DEPENDENCIES[dep["name"]]
        fields.append(f'package = "{existing["package"]}"')
        fields.append(f'version = "{existing["version"]}"')
    elif dep["name"] in SNAPSHOT_PACKAGES:
        fields.append(f'package = "{SNAPSHOT_PACKAGES[dep["name"]]}"')
        fields.append(f'version = "={SNAPSHOT_VERSION}"')
    else:
        if dep["source"] is None:
            raise ValueError(f'Unmapped local dependency: {dep["name"]}')
        if dep["rename"]:
            fields.append(f'package = "{dep["name"]}"')
        requirement = CONFIG["wgpu_version"] if dep["name"] == "wgpu" else dep["req"]
        if requirement == "*":
            raise ValueError(f'Unbounded release dependency: {dep["name"]}')
        fields.append(f'version = "{requirement}"')
    if not dep["uses_default_features"]:
        fields.append("default-features = false")
    if dep["features"]:
        features = ", ".join(toml_string(feature) for feature in dep["features"])
        fields.append(f"features = [{features}]")
    if dep["optional"]:
        fields.append("optional = true")
    return key, ", ".join(fields)


def render_deps(package, stage_dirs):
    groups = {}
    for dep in package["dependencies"]:
        if dep["kind"] == "dev":
            continue
        kind = dep["kind"] or "normal"
        target = dep["target"]
        groups.setdefault((kind, target), []).append(dep)
    lines = []
    titles = {
        ("normal", None): "[dependencies]",
        ("build", None): "[build-dependencies]",
    }
    for (kind, target), deps in groups.items():
        if target is None:
            lines.append(titles[(kind, None)])
        elif kind == "normal":
            lines.append(f"[target.{toml_string(target)}.dependencies]")
        else:
            lines.append(f"[target.{toml_string(target)}.{kind}-dependencies]")
        for dep in deps:
            key, body = dep_table(dep, stage_dirs)
            lines.append(f"{key} = {{ {body} }}")
        lines.append("")
    return "\n".join(lines)


def render_features(package):
    features = package.get("features") or {}
    if not features:
        return ""
    lines = ["[features]"]
    for name, values in features.items():
        rendered = ", ".join(toml_string(value) for value in values)
        lines.append(f"{name} = [{rendered}]")
    lines.append("")
    return "\n".join(lines)


LIB_KINDS = {"lib", "proc-macro", "rlib", "dylib", "cdylib", "staticlib"}


def lib_block(package, crate_root):
    libs = [
        target
        for target in package["targets"]
        if LIB_KINDS.intersection(target["kind"])
    ]
    if len(libs) != 1:
        raise SystemExit(f"{package['name']} has {len(libs)} libs")
    lib = libs[0]
    rel = Path(lib["src_path"]).relative_to(crate_root).as_posix()
    lines = ["[lib]", f"name = {toml_string(package['name'])}", f'path = "{rel}"']
    if "proc-macro" in lib["kind"]:
        lines.append("proc-macro = true")
    crate_types = [kind for kind in lib["kind"] if kind in {"rlib", "dylib", "cdylib", "staticlib"}]
    if crate_types and "lib" not in lib["kind"] and "proc-macro" not in lib["kind"]:
        rendered = ", ".join(toml_string(kind) for kind in crate_types)
        lines.append(f"crate-type = [{rendered}]")
    lines.append("")
    return "\n".join(lines)


def manifest(package, stage_dirs):
    description = DESCRIPTIONS.get(
        package["name"], "Support crate for Kinu's GPUI fork."
    )
    header = textwrap.dedent(
        f"""\
        [package]
        name = {toml_string(PACKAGES[package["name"]])}
        version = "{VERSION}"
        edition = {toml_string(package["edition"])}
        license = "Apache-2.0"
        publish = true
        description = {toml_string(description)}
        repository = "{REPOSITORY}"
        rust-version = "{CONFIG["rust_version"]}"

        autobins = false
        autoexamples = false
        autotests = false
        autobenches = false
        include = ["/src/**", "/resources/**", "/build-support/**", "/build.rs", "/Cargo.toml", "/README.md", "/LICENSE-APACHE", "/LICENSE-BASE-UI-MIT", "/NOTICE"]
        """
    )
    crate_root = Path(package["manifest_path"]).parent
    return (
        header
        + "\n"
        + lib_block(package, crate_root)
        + render_features(package)
        + render_deps(package, stage_dirs)
        + "\n[lints.rust]\n" + RUST_LINTS
    )


def ignore_copy(_dir, names):
    skipped = {"target", ".git"}
    return [name for name in names if name in skipped]


def validate_snapshot_sources(all_pkgs):
    """Reject changed helper sources rather than discarding local changes in a release."""
    for name in SNAPSHOT_PACKAGES:
        source = Path(all_pkgs[name]["manifest_path"]).parent
        actual = []
        for path in source.rglob("*.rs"):
            relative = path.relative_to(source)
            if path.is_file() and not set(relative.parts) & {"tests", "benches", "examples", "target"}:
                actual.append((relative.as_posix(), hashlib.sha256(path.read_bytes()).hexdigest()))
        fingerprint = hashlib.sha256(json.dumps(sorted(actual), separators=(",", ":")).encode()).hexdigest()
        if not actual or fingerprint != CONFIG["snapshot_source_hashes"][name]:
            raise ValueError(f"{name} changed from the verified snapshot sources; review reuse before release")


def main():
    parser = argparse.ArgumentParser(description="Generate Kinu release packages without publishing or modifying development manifests.")
    parser.add_argument("--output", type=Path, required=True)
    stage = parser.parse_args().output.resolve()
    if stage == ROOT or ROOT.is_relative_to(stage):
        raise ValueError("Release output cannot replace the source repository or an ancestor")
    all_pkgs = pkgs()
    validate_snapshot_sources(all_pkgs)
    if stage.exists():
        raise FileExistsError(f"Refusing to replace an existing release stage: {stage}")
    stage.mkdir()
    dirs = {}
    for name in PACKAGES:
        src = Path(all_pkgs[name]["manifest_path"]).parent
        dest = stage / "crates" / name
        shutil.copytree(src, dest, ignore=ignore_copy)
        dirs[name] = dest
    rel = {name: f"crates/{name}" for name in PACKAGES}
    paths = {name: f"../{name}" for name in PACKAGES}
    for name in PACKAGES:
        (dirs[name] / "Cargo.toml").write_text(
            manifest(all_pkgs[name], paths)
        )
        shutil.copyfile(ROOT / "LICENSE-APACHE", dirs[name] / "LICENSE-APACHE")
        if name == "kinu_ui":
            shutil.copyfile(ROOT / "LICENSE-BASE-UI-MIT", dirs[name] / "LICENSE-BASE-UI-MIT")
        (dirs[name] / "README.md").write_text(
            f'# {PACKAGES[name]}\n\n'
            + f'Part of [Kinu]({REPOSITORY}), a desktop UI foundation built on Zed\'s GPUI.\n\n'
            + '## Application dependencies\n\n```toml\n'
            + f'gpui = {{ package = "kinu-gpui", version = "={VERSION}" }}\n'
            + f'gpui_platform = {{ package = "kinu-gpui-platform", version = "={VERSION}", features = ["font-kit"] }}\n'
            + f'kinu_ui = "={VERSION}"\n```\n\n'
            + 'The Rust import names are `gpui`, `gpui_platform`, and `kinu_ui`.\n'
            + 'On Linux, enable `x11` and/or `wayland` on `gpui_platform`.\n'
            + f'Use Rust {CONFIG["rust_version"]}. On macOS, install Xcode and its Metal toolchain.\n\n'
            + '## License\n\nSee LICENSE-APACHE and NOTICE.\n'
            + ('Base UI attribution is provided in LICENSE-BASE-UI-MIT.\n' if name == "kinu_ui" else '')
        )
        notice = ROOT / "NOTICE"
        if notice.is_file():
            shutil.copyfile(notice, dirs[name] / "NOTICE")
        elif name != "kinu_ui":
            (dirs[name] / "NOTICE").write_text("Kinu contains modified code from Zed's GPUI, distributed under Apache-2.0.\nOriginal copyright and license notices in source files are retained.\n")
        else:
            (dirs[name] / "NOTICE").write_text("Kinu UI includes work adapted from Base UI. See LICENSE-BASE-UI-MIT for its copyright and license notice.\n")

    core_manifest = dirs["gpui"] / "Cargo.toml"
    core_text = core_manifest.read_text()
    capture_feature = 'screen-capture = ["scap"]'
    windows_dependencies = '[target."cfg(target_os = \\"windows\\")".dependencies]'
    if core_text.count(capture_feature) != 1 or core_text.count(windows_dependencies) != 1:
        raise ValueError("Screen-capture dependency layout changed; review the registry constraint")
    core_text = core_text.replace(capture_feature, 'screen-capture = ["scap", "dep:windows-capture"]')
    core_text = core_text.replace(windows_dependencies, windows_dependencies + '\nwindows-capture = { version = "' + CONFIG["windows_capture_version"] + '", optional = true }')
    core_manifest.write_text(core_text)

    apple = dirs["gpui_apple"]
    bundled = apple / "build-support/gpui/src"
    bundled.mkdir(parents=True)
    for filename in ("scene.rs", "geometry.rs", "color.rs", "window.rs", "platform.rs"):
        shutil.copyfile(ROOT / "crates/gpui/src" / filename, bundled / filename)
    for directory in ("window", "platform"):
        shutil.copytree(ROOT / "crates/gpui/src" / directory, bundled / directory)
    build = apple / "build.rs"
    original = build.read_text()
    needle = '.join("../gpui")'
    if original.count(needle) != 1:
        raise ValueError("Apple GPUI source lookup changed; review the packaging adaptation")
    build.write_text(original.replace(needle, '.join("build-support/gpui")'))

    adaptations = {}
    for source in (dirs["gpui_wgpu"] / "src").glob("*.rs"):
        original = source.read_text()
        adapted = original.replace("                default_queue: wgpu::QueueDescriptor::default(),\n", "").replace(".has_srgb_suffix()", ".is_srgb()")
        if "QueueDescriptor" in adapted or "default_queue" in adapted:
            raise ValueError(f"Review the released wgpu API adaptation: {source}")
        if adapted != original:
            source.write_text(adapted)
            adaptations[str(source.relative_to(stage))] = "Released wgpu 30.0.1 API"
    (stage / "packaging-adaptations.json").write_text(json.dumps(adaptations, indent=2) + "\n")
    members = ",\n    ".join(f'"{rel[name]}"' for name in order(all_pkgs))
    (stage / "Cargo.toml").write_text(
        "[workspace]\nresolver = \"2\"\nmembers = [\n    "
        + members
        + "\n]\n"
    )
    (stage / "rust-toolchain.toml").write_text(
        f'[toolchain]\nchannel = "{CONFIG["rust_version"]}"\nprofile = "minimal"\n'
    )
    (stage / "order.txt").write_text("\n".join(order(all_pkgs)) + "\n")
    print(f"staged {len(PACKAGES)} crates at {stage}")


if __name__ == "__main__":
    main()
