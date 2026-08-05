# FND-010 Audio/Media/Platform Contract Final Rereview

- Date: 2026-08-05
- Reviewer: AG-02 Real-Time Audio/DSP + AG-03 Cross-Platform Native/Release
- Candidate: `sha256:83a526ae59f083212805a957f48ae8c7776b00233dbae72251c5446e2785da66`
- Scope: AP-R01 focused rereview only
- Source changes by reviewer: none

## Decision

**APPROVED — AG-02 and AG-03 clear the remaining `RT-VETO` and `PORT-VETO` for FND-010 at this digest.**

No P0, P1, P2, or P3 contract finding remains in the focused scope. Runtime evidence for CoreAudio, WASAPI, callback instrumentation, and cross-platform rendering remains governed by later implementation/release gates and is not claimed by this interface approval.

## AP-R01 resolution

AP-R01 is closed:

- `NegotiatedStream.local_device_id` identifies the selected endpoint.
- `effective_mode` reports the actual shared/exclusive mode.
- `output_channels` states the callback plane count.
- `fallback_code: Option<DeviceFallbackCode>` provides a closed machine-readable result; optional diagnostic text is non-authoritative.
- `ChannelLayout::Discrete` and `UnknownPreserved` carry an explicit channel count.
- `ChannelLayout::channel_count()` rejects zero or mismatched discrete layouts.
- `NegotiatedStream::validate()` rejects zero callback bounds/buffers, invalid nominal bounds, and disagreement between `output_channels` and the layout count.
- ADR-0004 now makes the successful device-open fact set and these validation rules normative for CoreAudio/WASAPI adapters.

The revised model can express the same selected endpoint, effective mode, portable layout, and callback-plane count on both platforms. No remaining contract-source change is requested.

## Prior RT findings

The earlier callback/ownership findings remain closed: the versioned C ABI, non-RT graph publication and reclamation, publication/transport acknowledgement, exact fade/crossfade semantics, streaming render source, decoder EOS/shape contract, and `request_stop -> wait_stopped -> close` ownership return are unchanged in the reviewed source set.

## Verification

```text
source-set digest recipe
  PASS — 83a526ae59f083212805a957f48ae8c7776b00233dbae72251c5446e2785da66

cc -std=c11 -Wall -Wextra -Werror ... -fsyntax-only
  PASS

c++ -std=c++20 -Wall -Wextra -Werror ... -fsyntax-only
  PASS

cargo fmt --all --check
  PASS

cargo check --workspace --all-targets --locked --offline
  PASS

cargo test --workspace --all-targets --locked --offline
  PASS — 13 passed, 0 failed

cargo clippy --workspace --all-targets --locked --offline -- -D warnings
  PASS
```

Build artifacts were directed outside the repository. The C/C++ syntax checks and Rust gates establish local source validity; this approval does not mislabel them as Apple Silicon or Windows runtime evidence.
