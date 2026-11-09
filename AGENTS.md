All commit messages, code comments, README files, public documentation, UI text, and other outward-facing content in this repository must be written in English.

When updating GPUI-derived crates, record the corresponding Zed revision in UPSTREAM.

When changing a component, rendering behavior, or its verification, read the Git-ignored .local/implementation-status/ directory and update the component-level API coverage, per-OS implementation and verification, gallery status, and remaining work. Distinguish page creation, implementation, test success, and native interaction checks. Follow that directory's AGENTS.md.

When changing a component implementation or API, inspect the corresponding Longbridge component and its callers. Distinguish the state, input, layout, and rendering patterns adopted from Longbridge from differences deliberately not adopted. Record the reference revision and inspection scope in the Git-ignored internal ledger.
