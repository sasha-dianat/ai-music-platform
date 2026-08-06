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
headless integration on the tested host.

## Run the graph-connected render checkpoint

```sh
cargo run --locked --offline -p amp-cli -- graph-smoke .amp-work/graph-smoke
```

This command applies move, trim, split, gain, mute, fade, and crossfade commands to an owned
two-track project; builds and reuses content-addressed multiresolution waveform peaks from the same
verified immutable sources; compiles the resulting canonical state into the native C++ graph;
renders a master and selected-track stems; independently decodes them; verifies exact timing,
master/stem summing, repeat bytes, block-size invariance, peak/clipping, rights denial, and permit
replay; then publishes rights-bound WAVs and manifests. Evidence is written to
`.amp-work/graph-smoke/graph-output/graph-render-evidence.json`.

The checkpoint remains host-scoped. It does not claim compressed codecs, desktop/device support,
packaging, Apple Silicon/Windows runtime evidence, or cross-platform numerical conformance.

## Run the portable project recovery checkpoint

```sh
cargo run --locked --offline -p amp-cli -- project-recovery-smoke .amp-work/project-recovery-smoke
```

This command persists and replays a project, deterministically exports canonical genesis, complete
command history, and the required immutable media into collected package v1, imports it into fresh
SQLite/CAS stores, verifies the project and media, reproduces the exact package bytes, and reopens the
imported project. It writes the ignored package and machine-readable evidence under
`.amp-work/project-recovery-smoke/output/`. Migration rollback, startup materialization repair,
unknown-version rejection, corrupt-log failure, and malformed-package cases are covered by the
mandatory workspace test gate. See
[`CD-010-05 execution`](docs/implementation/15-cd-010-05-execution.md) for the precise claim boundary.

## Run the supported R0 interchange checkpoint

```sh
cargo run --locked --offline -p amp-cli -- interchange-smoke .amp-work/interchange-smoke
```

This command stages rights-authorized artifacts for the exact supported R0 profiles: a deterministic
DAWproject 1.0 audio arrangement with collected WAV media and a hash-bound AMP canonical sidecar;
the owned Type-1 SMF tempo/note fixture in both directions; and two sample-aligned PCM24 BWF v2
stems with a canonical manifest. It repeats the DAWproject export, imports the exact AMP profile,
validates MIDI and BWF bytes, and rejects corrupt DAWproject/MIDI/BWF plus misaligned-stem fixtures.

The mandatory gate additionally verifies the DAWproject ZIP with `unzip` and validates the emitted
XML using the pinned official schemas under `third_party/dawproject`. Evidence and retained artifacts
are written under `.amp-work/interchange-smoke/output/`. This is a narrow owned R0 profile, not a
claim of general third-party DAW interoperability, full editable MIDI, or external DAW round-trip.
