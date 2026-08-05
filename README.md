# AI Music Platform

This repository is implementing the R0 **AI Music Workbench Foundation** defined by the three authoritative root documents. It is not yet a production release and makes no unverified platform, rights, musical-quality, or productivity claims.

The first executable target is a portable headless flow:

```text
create → import immutable media → arrange/edit by validated commands
→ undo/redo → deterministic local mock → rights authorization
→ render/export + provenance/interchange reports → save/reopen/hash
```

The durable architecture is `UI/adapters → application → domain → ports ← infrastructure`. The real-time C++20 engine consumes immutable graph snapshots and does not call storage, UI, network, provider, rights, or logging services from its callback.

Start with [the Foundation plan](docs/implementation/06-foundation-plan.md) once present, [the task board](docs/implementation/team/task-board.yaml), and [the interface registry](docs/implementation/team/interface-registry.md). Current evidence and limitations are tracked in [the release index](docs/implementation/team/release-evidence-index.md).

## Run the headless Foundation checkpoint

Rust 1.97.1 is pinned by `rust-toolchain.toml`. From the repository root:

```sh
cargo run --locked --offline -p amp-cli -- smoke .amp-work/foundation-smoke
```

The command imports an owned WAV fixture into immutable CAS, validates an immutable prompt and
recipe, persists an edit plus compensating undo/redo groups in SQLite, replays and reopens the
project, executes the deterministic no-network mock provider through the CAS output sink, evaluates
rights for provider processing plus WAV/MIDI export, independently re-decodes the WAV and validates
the Type-1 SMF, and only then publishes each artifact through a one-time export permit. It writes
local, ignored evidence to:

- `.amp-work/foundation-smoke/output/foundation-evidence.json`
- `.amp-work/foundation-smoke/output/foundation.wav`
- `.amp-work/foundation-smoke/output/foundation.mid`

Run the complete local gate with `scripts/check-foundation.sh`. This checkpoint proves the portable
headless integration on the tested host; it does not claim graph-connected multitrack WAV render,
compressed codecs, desktop/device support, packaging, or cross-platform completion.
