# Foundation Risk Register

| ID | Risk | Severity | Mitigation / gate | State |
|---|---|---:|---|---|
| RISK-001 | Greenfield scope expands beyond R0. | critical | Task board limits implementation to the Foundation vertical slice. | active |
| RISK-002 | UI/runtime dependency silently drops Monterey Intel. | critical | Shell ADR requires minimum-OS and real host evidence before acceptance. | active |
| RISK-003 | Multi-language boundaries slow integration. | high | Freeze small serialized ports; keep domain ownership singular. | active |
| RISK-004 | Decoder or packaging dependency has unsuitable license/slices. | critical | Dependency manifest and official-source audit before release use. | active |
| RISK-005 | Project hash differs by OS/locale/path normalization. | critical | Canonical fixtures, Unicode cases, cross-platform CI and semantic tree hash. | active |
| RISK-006 | Undo inverses lose media/edit intent. | critical | Command property tests and producer golden workflow review. | active |
| RISK-007 | Callback accesses control/storage work. | critical | Immutable snapshots, fixed buffers, RT instrumentation/static review. | active |
| RISK-008 | Export bypasses missing/expired rights. | critical | Central fail-closed export authorization port and negative tests. | active |
| RISK-009 | Interchange skeleton appears feature-complete. | high | Adapter status and every loss category surfaced in reports/UI. | active |
| RISK-010 | Compilation is misreported as runtime support. | critical | Evidence labels enforced in release index. | controlled |
| RISK-011 | No Apple Silicon or Windows hardware is currently attached. | high | CI can prove compilation/tests; runtime support remains unverified pending labs. | active |
