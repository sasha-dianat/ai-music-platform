# Foundation Dependency Graph

```mermaid
flowchart LR
  A["Authoritative source audit"] --> B["Independent audits"]
  B --> C["ADRs and Version 1 interface freeze"]
  C --> D["Portable domain, command log, project store, CAS"]
  D --> E["Media decode, graph, playback, offline render"]
  D --> F["Prompt, provider mock, rights, provenance, interchange"]
  E --> G["Desktop Workbench workflow"]
  F --> G
  G --> H["Cross-platform, golden workflow, package evidence"]
```

Integration follows dependency order. The desktop shell never owns canonical state; it dispatches application commands. The real-time graph consumes immutable snapshots and never calls storage, UI, AI, rights, or interchange services.
