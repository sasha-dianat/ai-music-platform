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
