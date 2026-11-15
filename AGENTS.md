All commit messages, code comments, README files, public documentation, UI text, and other outward-facing content in this repository must be written in English.

When updating GPUI-derived crates, record the corresponding Zed revision in UPSTREAM.

When changing a component, rendering behavior, or its verification, read the Git-ignored .local/implementation-status/ directory and update the component-level API coverage, per-OS implementation and verification, gallery status, and remaining work. Distinguish page creation, implementation, test success, and native interaction checks. Follow that directory's AGENTS.md.

When changing a component implementation or API, inspect the corresponding Longbridge component and its callers. Distinguish the state, input, layout, and rendering patterns adopted from Longbridge from differences deliberately not adopted. Record the reference revision and inspection scope in the Git-ignored internal ledger.

For every styled component, all implementing agents must read the pinned canonical reference source, its actual demo callers, and applicable shared style and motion definitions before implementing it. Use Fluid Functionalism for components with a corresponding reference. For additions without that counterpart, inspect the corresponding upstream shadcn source and actual callers for behavior and composition, then follow the canonical Kinu design principles; do not silently substitute its styling. Compare focus, hover, active, disabled, invalid, animation, stacking, and clipping behavior as well as dimensions and colors. Record the source revision, inspected files, and any substitutions or remaining differences in the internal ledger. Do not treat a substitute such as an outline for a shadow ring as equivalent without verifying the rendered result. Include this requirement when delegating styled component work.

Canonical component previews use the bundled variable Inter face and the common theme settings. Consumer font settings remain owned by the project theme; installation presets do not introduce a second component implementation.

## Mandatory API reuse and implementation ownership

This rule applies to every contributor and sub-agent, to new components, fixes, and audits, and to canonical components and preserved reference implementations.

- For rendering, layout, and platform capabilities, use this order of preference: existing upstream GPUI APIs, existing Kinu shared rendering APIs, then component-specific implementation only for behavior or composition genuinely specific to that component.
- Before adding a shared API or component-local implementation, inspect both upstream GPUI and the existing Kinu extensions. Trace the relevant callers, state, input, layout, and rendering paths; a name search alone is not sufficient. Reuse an existing API when it satisfies the requirement.
- Do not create a custom API that duplicates an existing upstream GPUI capability. Do not implement a capability locally in a component when an existing shared API already provides it.
- If neither layer provides a required general capability, explain the concrete gap and proposed shared implementation. Obtain user approval before changing the rendering layer. Do not substitute a component-local workaround while avoiding that decision.
- Keep reusable rendering, layout, clipping, coordinate conversion, scrolling, and visual-effect mechanics in the appropriate shared layer. Do not duplicate them as per-component offsets, corrections, or rendering code. Keep component-specific interaction rules, controlled state, selection, validation, and composition in kinu_ui; reuse does not mean moving component behavior into the renderer.
- Record the inspected APIs, source revisions, adopted implementation, and remaining gaps in the existing Git-ignored internal ledger. Include this rule explicitly in delegated tasks and independently verify compliance before accepting a sub-agent's work.

## Mandatory canonical design acceptance

This is a primary acceptance requirement for every component implementation, migration, fix, and audit, including delegated work.

- The goal is a coherent Kinu component designed within the Fluid-derived system. Preserving a public API, behavior, content, and useful examples does not require preserving Standard's old styling. Do not redefine migration as copying the old component and replacing its font, color, or radius tokens.
- Start with already implemented canonical Kinu components: inspect the relevant running gallery pages and trace their registry originals, shared helpers, theme settings, and callers before designing another solution. Use these existing implementations and visible comparisons to apply the shared system efficiently. Continue to inspect required pinned external sources; external exploration must not replace inspecting the working Kinu implementation.
- A missing one-to-one Fluid component does not relax the design standard. Derive the component's presentation from its role and the shared system. Do not use the missing reference as an excuse, preserve legacy styling by default, or substitute another component wholesale without checking semantic and behavioral differences.
- Review color and surface hierarchy, typography, weights, spacing, density, shape, icon geometry, layout, and applicable motion together. Record why each background token or derived overlay fits the component's role and surrounding surface. A token being shared does not by itself make its use appropriate. Default and compact density must change the relevant dimensions together.
- Before marking a component complete or increasing accepted progress counts, personally compare its native output with the relevant existing canonical components under matching conditions. Check all displayed examples, applicable states, light/dark appearance, text/icon alignment, clipping, and action placement/operation. Inspect the actual result for design coherence; displaying successfully is not design acceptance.
- Compilation, tests, source-copy checks, and a running-app screenshot are supporting evidence. None proves design consistency. Do not replace this review with test success, a font/radius substitution, a source-body hash, or a worker's claim. Record unverified states precisely; do not invent additional animation or checks unrelated to the component's contract.
- Delegation must state the canonical comparator pages/files, relevant shared design rules, behavior that must stay intact, and required native comparisons. The integration owner independently reviews the result against this section before acceptance. Do not delegate only a mechanical token replacement.
- If these conditions are not met, retain the implementation and test evidence separately, keep design acceptance incomplete, and continue correcting the component. Never silently lower the acceptance standard to finish a step.
