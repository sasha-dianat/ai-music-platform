# Foundation Council Charter

Status: active
Product stage: R0 — AI Music Workbench Foundation
Authority: `Codex_Master_Prompt_AI_Music_Platform_v3.md`, then the handbook and core YAML in their declared order.

## Mission

Deliver the smallest coherent, production-oriented Workbench slice while preserving the path to Producer and Live editions. Correctness, real-time safety, project integrity, portability, rights/privacy, and independent evidence outrank feature breadth.

## Active roles

| Role | R0 responsibility | Veto |
|---|---|---|
| AG-00 | architecture, task graph, interface freeze, integration | hard invariant conflicts |
| AG-01 | producer workflow and audible acceptance | `MUSIC-VETO` |
| AG-02 | media, graph, render, callback safety | `RT-VETO` |
| AG-03 | macOS/Windows dependencies, build and packaging | `PORT-VETO` |
| AG-04 | domain, commands, serializer, project store, CAS | `DATA-VETO` |
| AG-05 | prompt/recipe/provider/job contracts | provider or lineage coupling |
| AG-06 | desktop workflow, accessibility, keyboard operation | usability/accessibility blocker |
| AG-07 | rights, consent, provenance, secrets, export policy | `SEC-VETO` |
| AG-08 | independent tests and release evidence | `QA-VETO` |
| AG-09 | integration order and evidence ledger | integration gate failure |
| AG-10 | DAWproject, MIDI, stems/BWF and loss reports | `INTEROP-VETO` |

AG-11 and AG-12 are consultation-only during R0 so current contracts do not block future instrument, mixer, recording, or DJ work.

## Operating rules

- Work begins from a task-board record with requirement IDs, path ownership, inputs, outputs, and acceptance tests.
- Frozen interfaces have one writer at a time. Changes require a decision-log entry and affected tests.
- Implementers do not approve their own work. Until a separate reviewer is available, status remains `implemented_unverified`.
- Project state changes only through validated commands. Original assets are immutable.
- No heap allocation, locks, I/O, network, inference, UI calls, or normal logging occur in the audio callback.
- Compatibility claims use: `verified`, `compiled_not_runtime_tested`, `unsupported`, or `planned`.
- Any interchange loss is included in an `InterchangeReport`; no silent loss is accepted.
- Rights policy is evaluated before cloud/provider execution and again before export.

## Handoff format

Every implementation or review handoff records: task, role, status, requirements, observations, assumptions, files and interfaces changed, tests/results, performance, platform evidence, musical workflow evidence, security/rights, interchange, limitations, review request, and next handoff.
