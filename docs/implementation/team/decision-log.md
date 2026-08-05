# Decision Log

| ID | Status | Decision | Rationale | Consequences |
|---|---|---|---|---|
| DLOG-001 | accepted | Begin with R0 Workbench Foundation only. | Binding master prompt and DEC-002. | Producer and Live features remain contract consultations, not implementation work. |
| DLOG-002 | accepted | Treat this repository as greenfield and preserve all three blueprint files verbatim. | Initial inspection found no source tree or VCS metadata. | Architecture and build scaffolding must be created. |
| DLOG-003 | accepted | Record compatibility by evidence class, never inference. | NFR-037 and INV-019. | Current Monterey Intel host may provide runtime evidence; other targets remain planned/compiled-only. |
| DLOG-004 | proposed | Use C++20 for the RT audio core, Rust for new non-RT core/services, and TypeScript for UI/control after shell qualification. | DEC-004 through DEC-006. | Requires a pinned Rust toolchain and narrow language boundaries; shell choice remains open. |
| DLOG-005 | accepted | Build and verify a headless import/edit/save/mock/export slice before desktop UI. | The executable checkpoint now exercises canonical contracts without prematurely locking the shell. | Desktop task depends on tested application interfaces, not the reverse. |
| DLOG-006 | accepted | R0 Foundation scope overrides the broader YAML launch-MVP list for this increment. | The master prompt explicitly requires the Foundation first; the handbook schedules semantic/remix/DJ work in R1. | No R1 capability starts before Foundation verification. |
| DLOG-007 | accepted | Use explicit linear-amplitude fades and complementary-linear crossfade relationships in schema v1. | It is audible, visible, versionable, and deterministic without platform transcendental differences. | Equal-power and other curves require new versioned curve IDs and tests. |
| DLOG-008 | accepted | MIDI R0 is a real Type-1 SMF conformance fixture/writer, explicitly not full MIDI authoring. | It avoids an empty fake skeleton without expanding R0 into Producer MIDI work. | Interchange reports must disclose the limited profile. |
| DLOG-009 | accepted | All exports fail closed without applicable rights; self-declaration can at most authorize private local export with obligations. | Satisfies INV-008/SEC-012 while preserving a usable local fixture flow. | Commercial/distribution mode requires stronger policy evidence. |
| DLOG-010 | accepted | Separate repeat byte determinism from cross-platform numerical render conformance. | Floating-point architecture differences cannot be inferred away. | Cross-platform tolerance is set only from measured reference renders. |
| DLOG-011 | accepted | Defer physical CAS garbage collection and all erasure claims. | Reachability spans undo, provenance, exports, backups, and future legal holds. | Initial delete operations remove references only and report retention honestly. |
