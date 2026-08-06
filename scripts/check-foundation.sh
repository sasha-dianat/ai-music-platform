#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_dir"

cargo fmt --all --check
cargo test --workspace --all-targets --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo run --locked --offline -p amp-cli -- smoke .amp-work/foundation-smoke
cargo run --locked --offline -p amp-cli -- graph-smoke .amp-work/graph-smoke
cargo run --locked --offline -p amp-cli -- project-recovery-smoke .amp-work/project-recovery-smoke

clang -std=c11 -Wall -Wextra -Werror -fsyntax-only -x c \
  native/audio-engine/include/amp/audio_engine_v1.h
clang++ -std=c++20 -Wall -Wextra -Werror -fsyntax-only -x c++ \
  native/audio-engine/include/amp/audio_engine_v1.h

if [[ -f native/audio-engine/CMakeLists.txt ]]; then
  cmake -S native/audio-engine -B build/audio-engine -G Ninja \
    -DCMAKE_BUILD_TYPE=RelWithDebInfo
  cmake --build build/audio-engine
  ctest --test-dir build/audio-engine --output-on-failure
fi

git diff --check
