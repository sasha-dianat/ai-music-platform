# Build Tasks: CD-000 Full-Platform Baseline

Generated from: `docs/implementation/10-complete-commercial-platform-program.md`
Date: 2026-08-06
Issue: #8
Branch: `agent/cd-000-program-baseline`

## Source and evidence recovery

- [x] **Preserve the damaged checkout:** Audit the external-drive Git database read-only and record the
  invalid refs/missing objects without resetting or overwriting it. _Reuses: GitHub commit `658378c`;
  creates: recovery evidence and safe worktree._
- [x] **Recover the provenance/manifest slice:** Reapply the exact recoverable CLI and rights files,
  reconstruct domain lineage invariants, and pass the full Foundation gate. _Reuses: project core,
  rights policy, WAV adapter, CLI smoke; modifies: domain, rights/provenance, CLI._

## Complete program control

- [x] **Inventory the whole blueprint:** Count and map all FR/NFR/SEC/DEC/D/INV/C/API/EV/AS surfaces
  into 23 capability families and 16 phases. _Reuses: the three authoritative blueprints; creates:
  `complete-traceability-matrix.yaml`._
- [x] **Register phase ownership:** Bind CD-000 through CD-150 to GitHub issues #8–#23, owners,
  reviewers, dependencies, tests, and release milestones. _Modifies: complete-platform board and
  GitHub registry; reuses: PR #7._
- [x] **Register unblock inputs:** Identify source-control, shell, codec, platform-lab, signing,
  plugin, proprietary integration, provider, content, and commercial blockers with accountable owners.
  _Creates: `cd-000-blocker-register.yaml`._
- [x] **Define truthful evidence and change control:** Preserve the six evidence labels, protected
  branches, one primary issue per PR, mandatory veto owners, semantic tags, migration documentation,
  and no unverified release claims. _Reuses: CONTRIBUTING, program plan, evidence index._

## CD-010 handoff

- [x] **Close provenance/manifest task packet:** Document recovered functionality, negative tests,
  artifacts, limitations, and reviewers. _Creates: CD-010-01 packet; modifies: Foundation evidence._
- [x] **Prepare graph-connected render packet:** Bound the next vertical slice to immutable graph →
  deterministic PCM/WAV/stems with RT and audible acceptance, excluding codecs/devices/UI. _Creates:
  CD-010-02 packet; reuses: audio kernel, WAV adapter, domain graph._

## Review and external approvals

- [ ] **Traceability review:** AG-04/08 verify complete counts, range coverage, test gates, and no
  requirement loss. _Modifies: traceability dispositions after review._
- [ ] **Domain veto review:** AG-02/03/05/06/07/10/11/12 approve ownership and phase boundaries in
  their domains. _Reuses: issue #8 and PR evidence._
- [ ] **Owner-input review:** Project, business, and legal owners acknowledge BLK-001 through BLK-010
  and name the actual organizations/people who will provide each input. _Modifies: blocker states._
- [ ] **CD-000 exit review:** Release council confirms 100% inventory coverage, no unowned surface,
  and authorizes CD-010 execution. _Creates: reviewed CD-000 completion record._
