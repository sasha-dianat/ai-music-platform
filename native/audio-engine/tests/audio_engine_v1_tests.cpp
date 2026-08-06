#include "amp/audio_engine_v1.h"

#include <array>
#include <atomic>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <exception>
#include <iostream>
#include <limits>
#include <memory>
#include <new>
#include <stdexcept>
#include <string_view>
#include <utility>
#include <vector>

#if defined(_WIN32)
#include <malloc.h>
#endif

namespace allocation_probe {

std::atomic<bool> enabled{false};
std::atomic<std::size_t> allocations{0U};
std::atomic<std::size_t> frees{0U};

void *allocate(const std::size_t size) {
  if (enabled.load(std::memory_order_relaxed)) {
    allocations.fetch_add(1U, std::memory_order_relaxed);
  }
  if (auto *memory = std::malloc(size == 0U ? 1U : size); memory != nullptr) {
    return memory;
  }
  throw std::bad_alloc{};
}

void release(void *memory) noexcept {
  if (memory != nullptr && enabled.load(std::memory_order_relaxed)) {
    frees.fetch_add(1U, std::memory_order_relaxed);
  }
  std::free(memory);
}

void *allocate_aligned(const std::size_t size, const std::size_t alignment) {
  if (enabled.load(std::memory_order_relaxed)) {
    allocations.fetch_add(1U, std::memory_order_relaxed);
  }
#if defined(_WIN32)
  if (auto *memory = _aligned_malloc(size == 0U ? 1U : size, alignment); memory != nullptr) {
    return memory;
  }
#else
  void *memory = nullptr;
  if (posix_memalign(&memory, alignment, size == 0U ? 1U : size) == 0) {
    return memory;
  }
#endif
  throw std::bad_alloc{};
}

void release_aligned(void *memory) noexcept {
  if (memory != nullptr && enabled.load(std::memory_order_relaxed)) {
    frees.fetch_add(1U, std::memory_order_relaxed);
  }
#if defined(_WIN32)
  _aligned_free(memory);
#else
  std::free(memory);
#endif
}

} // namespace allocation_probe

void *operator new(const std::size_t size) { return allocation_probe::allocate(size); }
void *operator new[](const std::size_t size) { return allocation_probe::allocate(size); }
void operator delete(void *memory) noexcept { allocation_probe::release(memory); }
void operator delete[](void *memory) noexcept { allocation_probe::release(memory); }
void operator delete(void *memory, const std::size_t) noexcept {
  allocation_probe::release(memory);
}
void operator delete[](void *memory, const std::size_t) noexcept {
  allocation_probe::release(memory);
}
void *operator new(const std::size_t size, const std::align_val_t alignment) {
  return allocation_probe::allocate_aligned(size, static_cast<std::size_t>(alignment));
}
void *operator new[](const std::size_t size, const std::align_val_t alignment) {
  return allocation_probe::allocate_aligned(size, static_cast<std::size_t>(alignment));
}
void operator delete(void *memory, const std::align_val_t) noexcept {
  allocation_probe::release_aligned(memory);
}
void operator delete[](void *memory, const std::align_val_t) noexcept {
  allocation_probe::release_aligned(memory);
}
void operator delete(void *memory, const std::size_t, const std::align_val_t) noexcept {
  allocation_probe::release_aligned(memory);
}
void operator delete[](void *memory, const std::size_t, const std::align_val_t) noexcept {
  allocation_probe::release_aligned(memory);
}

namespace {

struct EngineDeleter final {
  void operator()(AmpAudioEngineV1 *engine) const noexcept { amp_audio_engine_destroy_v1(engine); }
};

using Engine = std::unique_ptr<AmpAudioEngineV1, EngineDeleter>;

[[noreturn]] void fail(const std::string_view message) {
  throw std::runtime_error(std::string{message});
}

void require(const bool condition, const std::string_view message) {
  if (!condition) {
    fail(message);
  }
}

void require_near(const float actual, const float expected, const float tolerance,
                  const std::string_view message) {
  if (std::fabs(actual - expected) > tolerance) {
    fail(message);
  }
}

[[nodiscard]] AmpHash256V1 hash(const std::uint8_t identity) noexcept {
  AmpHash256V1 value{};
  value.bytes[0] = identity;
  return value;
}

void set_uuid(std::uint8_t (&uuid)[16], const std::uint8_t identity) noexcept {
  std::fill_n(uuid, 16U, 0U);
  uuid[0] = identity;
}

[[nodiscard]] Engine create_engine(const std::uint32_t channels = 1U,
                                   const std::uint32_t maximum_block_frames = 64U) {
  const AmpEngineConfigV1 config{
      AMP_AUDIO_ABI_V1, 48'000U, channels, maximum_block_frames, 8U, 32U};
  AmpAudioStatusV1 status = AMP_AUDIO_INVALID_STATE_V1;
  Engine engine{amp_audio_engine_create_v1(&config, &status)};
  require(engine != nullptr, "engine creation failed");
  require(status == AMP_AUDIO_OK_V1, "engine creation returned wrong status");
  return engine;
}

void register_asset(AmpAudioEngineV1 *engine, const AmpHash256V1 &identity,
                    const std::vector<std::vector<float>> &channels) {
  require(!channels.empty(), "test asset requires a channel");
  const auto frame_count = channels.front().size();
  std::vector<const float *> planes;
  planes.reserve(channels.size());
  for (const auto &channel : channels) {
    require(channel.size() == frame_count, "test asset shape mismatch");
    planes.push_back(channel.data());
  }
  const AmpPcmAssetV1 asset{identity,
                            48'000U,
                            static_cast<std::uint32_t>(channels.size()),
                            static_cast<std::uint64_t>(frame_count),
                            planes.data()};
  require(amp_audio_engine_register_pcm_v1(engine, &asset) == AMP_AUDIO_OK_V1,
          "asset registration failed");
}

[[nodiscard]] AmpRenderClipV1 clip(const std::uint8_t uuid_identity,
                                   const AmpHash256V1 &asset_hash,
                                   const std::int64_t timeline_start,
                                   const std::uint64_t source_start,
                                   const std::uint64_t duration) noexcept {
  AmpRenderClipV1 value{};
  set_uuid(value.clip_uuid, uuid_identity);
  value.asset_hash = asset_hash;
  value.timeline_start = timeline_start;
  value.source_start = source_start;
  value.duration_frames = duration;
  return value;
}

[[nodiscard]] AmpRenderTrackV1 track(const AmpRenderClipV1 *clips,
                                     const std::uint32_t clip_count,
                                     const std::int32_t gain_millidb = 0) noexcept {
  AmpRenderTrackV1 value{};
  set_uuid(value.track_uuid, 1U);
  value.gain_millidb = gain_millidb;
  value.clips = clips;
  value.clip_count = clip_count;
  return value;
}

[[nodiscard]] AmpGraphSnapshotV1 graph(const AmpRenderTrackV1 *tracks,
                                       const std::uint32_t track_count,
                                       const std::uint64_t publication_sequence,
                                       const std::int64_t position = 0,
                                       const bool playing = true) noexcept {
  AmpGraphSnapshotV1 value{};
  value.abi_version = AMP_AUDIO_ABI_V1;
  value.publication_sequence = publication_sequence;
  value.transport_transition_sequence = publication_sequence;
  value.transport_position = position;
  value.playing = playing ? 1U : 0U;
  value.tracks = tracks;
  value.track_count = track_count;
  return value;
}

struct RenderResult final {
  std::vector<std::vector<float>> samples;
  AmpProcessStatusV1 status{};
};

[[nodiscard]] RenderResult render(AmpAudioEngineV1 *engine, const std::uint32_t channels,
                                  const std::uint32_t frames, const float initial = -99.0F) {
  RenderResult result{};
  result.samples.assign(channels, std::vector<float>(frames, initial));
  std::vector<float *> planes;
  planes.reserve(channels);
  for (auto &channel : result.samples) {
    planes.push_back(channel.data());
  }
  const AmpProcessBlockV1 block{
      planes.data(), channels, frames, 0, 0U, 0U, 0U, 0U};
  result.status = amp_audio_engine_process_v1(engine, &block);
  return result;
}

void publish_single_clip(AmpAudioEngineV1 *engine, AmpRenderClipV1 &source_clip,
                         const std::uint64_t sequence, const std::int64_t position = 0,
                         const bool playing = true, const std::int32_t track_gain = 0) {
  const auto source_track = track(&source_clip, 1U, track_gain);
  const auto source_graph = graph(&source_track, 1U, sequence, position, playing);
  require(amp_audio_engine_publish_graph_v1(engine, &source_graph) == AMP_AUDIO_OK_V1,
          "single-clip publication failed");
}

void test_config_and_pcm_validation() {
  AmpEngineConfigV1 invalid{};
  invalid.abi_version = AMP_AUDIO_ABI_V1;
  AmpAudioStatusV1 status = AMP_AUDIO_OK_V1;
  require(amp_audio_engine_create_v1(&invalid, &status) == nullptr,
          "invalid config unexpectedly created an engine");
  require(status == AMP_AUDIO_INVALID_ARGUMENT_V1, "invalid config status mismatch");

  auto engine = create_engine();
  const std::array<float, 2U> samples{0.0F, std::numeric_limits<float>::quiet_NaN()};
  const float *planes[]{samples.data()};
  const AmpPcmAssetV1 asset{hash(1U), 48'000U, 1U, samples.size(), planes};
  require(amp_audio_engine_register_pcm_v1(engine.get(), &asset) ==
              AMP_AUDIO_INVALID_ARGUMENT_V1,
          "non-finite PCM was accepted");
}

void test_impulse_timing_and_gain() {
  auto engine = create_engine();
  const auto asset_hash = hash(2U);
  register_asset(engine.get(), asset_hash, {{1.0F, 0.0F, 0.0F, 0.0F, 0.0F}});
  auto source_clip = clip(2U, asset_hash, 3, 0U, 5U);
  source_clip.gain_millidb = -6'000;
  publish_single_clip(engine.get(), source_clip, 1U, 0, true, -6'000);

  const auto result = render(engine.get(), 1U, 8U);
  require(result.status.rendered_frames == 8U, "impulse render frame count mismatch");
  const auto expected_gain = static_cast<float>(std::pow(10.0, -12'000.0 / 20'000.0));
  for (std::size_t index = 0U; index < result.samples[0].size(); ++index) {
    require_near(result.samples[0][index], index == 3U ? expected_gain : 0.0F, 1.0e-6F,
                 "impulse timing/gain mismatch");
  }
}

void test_pcm_and_graph_inputs_are_deep_copied() {
  auto engine = create_engine();
  const auto asset_hash = hash(16U);
  std::vector<std::vector<float>> source{{0.25F}};
  register_asset(engine.get(), asset_hash, source);
  source[0][0] = -0.75F;

  auto source_clip = clip(19U, asset_hash, 0, 0U, 1U);
  auto source_track = track(&source_clip, 1U);
  const auto source_graph = graph(&source_track, 1U, 1U);
  require(amp_audio_engine_publish_graph_v1(engine.get(), &source_graph) == AMP_AUDIO_OK_V1,
          "deep-copy graph publication failed");
  source_clip.timeline_start = 100;
  source_clip.muted = 1U;
  source_track.muted = 1U;

  const auto result = render(engine.get(), 1U, 1U);
  require(result.samples[0][0] == 0.25F,
          "registered PCM or published graph retained caller-owned storage");
}

void test_fade_endpoint_vectors() {
  auto engine = create_engine();
  const auto asset_hash = hash(3U);
  register_asset(engine.get(), asset_hash, {{1.0F, 1.0F, 1.0F, 1.0F}});

  auto fade_in_clip = clip(3U, asset_hash, 0, 0U, 4U);
  fade_in_clip.has_fade_in = 1U;
  fade_in_clip.fade_in = AmpFadeV1{4U, AMP_FADE_LINEAR_AMPLITUDE_V1};
  publish_single_clip(engine.get(), fade_in_clip, 1U);
  const auto rising = render(engine.get(), 1U, 4U);
  const std::array<float, 4U> rising_expected{0.0F, 1.0F / 3.0F, 2.0F / 3.0F, 1.0F};
  for (std::size_t index = 0U; index < rising_expected.size(); ++index) {
    require_near(rising.samples[0][index], rising_expected[index], 1.0e-6F,
                 "fade-in endpoint vector mismatch");
  }

  auto fade_out_clip = clip(4U, asset_hash, 0, 0U, 4U);
  fade_out_clip.has_fade_out = 1U;
  fade_out_clip.fade_out = AmpFadeV1{4U, AMP_FADE_LINEAR_AMPLITUDE_V1};
  publish_single_clip(engine.get(), fade_out_clip, 2U);
  const auto falling = render(engine.get(), 1U, 4U);
  const std::array<float, 4U> falling_expected{1.0F, 2.0F / 3.0F, 1.0F / 3.0F, 0.0F};
  for (std::size_t index = 0U; index < falling_expected.size(); ++index) {
    require_near(falling.samples[0][index], falling_expected[index], 1.0e-6F,
                 "fade-out endpoint vector mismatch");
  }
}

[[nodiscard]] std::vector<float> render_crossfade_side(const bool render_left) {
  auto engine = create_engine();
  const auto left_hash = hash(4U);
  const auto right_hash = hash(5U);
  const std::vector<float> ones(4U, 1.0F);
  const std::vector<float> zeroes(4U, 0.0F);
  register_asset(engine.get(), left_hash, {render_left ? ones : zeroes});
  register_asset(engine.get(), right_hash, {render_left ? zeroes : ones});

  std::array<AmpRenderClipV1, 2U> clips{
      clip(5U, left_hash, 0, 0U, 4U), clip(6U, right_hash, 0, 0U, 4U)};
  const auto source_track = track(clips.data(), static_cast<std::uint32_t>(clips.size()));
  AmpRenderCrossfadeV1 crossfade{};
  std::copy_n(clips[0].clip_uuid, 16U, crossfade.left_clip_uuid);
  std::copy_n(clips[1].clip_uuid, 16U, crossfade.right_clip_uuid);
  crossfade.timeline_start = 0;
  crossfade.duration_frames = 4U;
  crossfade.curve = AMP_CROSSFADE_COMPLEMENTARY_LINEAR_V1;
  auto source_graph = graph(&source_track, 1U, 1U);
  source_graph.crossfades = &crossfade;
  source_graph.crossfade_count = 1U;
  require(amp_audio_engine_publish_graph_v1(engine.get(), &source_graph) == AMP_AUDIO_OK_V1,
          "crossfade publication failed");
  return render(engine.get(), 1U, 4U).samples[0];
}

void test_crossfade_endpoint_vectors() {
  const auto left = render_crossfade_side(true);
  const auto right = render_crossfade_side(false);
  const std::array<float, 4U> left_expected{1.0F, 2.0F / 3.0F, 1.0F / 3.0F, 0.0F};
  const std::array<float, 4U> right_expected{0.0F, 1.0F / 3.0F, 2.0F / 3.0F, 1.0F};
  for (std::size_t index = 0U; index < left_expected.size(); ++index) {
    require_near(left[index], left_expected[index], 1.0e-6F,
                 "left crossfade vector mismatch");
    require_near(right[index], right_expected[index], 1.0e-6F,
                 "right crossfade vector mismatch");
  }
}

void test_block_size_and_split_equivalence() {
  auto whole_engine = create_engine();
  auto split_engine = create_engine();
  const auto asset_hash = hash(6U);
  const std::vector<float> samples{0.0F, 0.25F, -0.5F, 0.75F, 1.0F, -1.0F,
                                   0.125F, -0.25F, 0.5F, 0.625F, -0.75F, 0.0F};
  register_asset(whole_engine.get(), asset_hash, {samples});
  register_asset(split_engine.get(), asset_hash, {samples});
  auto source_clip = clip(7U, asset_hash, 0, 0U, samples.size());
  publish_single_clip(whole_engine.get(), source_clip, 1U);
  publish_single_clip(split_engine.get(), source_clip, 1U);

  const auto whole = render(whole_engine.get(), 1U, static_cast<std::uint32_t>(samples.size()));
  const auto first = render(split_engine.get(), 1U, 5U);
  const auto second = render(split_engine.get(), 1U, 7U);
  std::vector<float> split = first.samples[0];
  split.insert(split.end(), second.samples[0].begin(), second.samples[0].end());
  require(whole.samples[0] == split, "block-size/split render changed samples");
}

void test_stable_summing_order_and_final_silence() {
  auto engine = create_engine();
  const auto large_hash = hash(11U);
  const auto negative_large_hash = hash(12U);
  const auto unit_hash = hash(13U);
  const auto negative_unit_hash = hash(14U);
  register_asset(engine.get(), large_hash, {{1.0e20F}});
  register_asset(engine.get(), negative_large_hash, {{-1.0e20F}});
  register_asset(engine.get(), unit_hash, {{1.0F}});
  register_asset(engine.get(), negative_unit_hash, {{-1.0F}});

  std::array<AmpRenderClipV1, 3U> ordered_clips{
      clip(13U, large_hash, 0, 0U, 1U), clip(14U, negative_large_hash, 0, 0U, 1U),
      clip(15U, unit_hash, 0, 0U, 1U)};
  const auto ordered_track =
      track(ordered_clips.data(), static_cast<std::uint32_t>(ordered_clips.size()));
  const auto ordered_graph = graph(&ordered_track, 1U, 1U);
  require(amp_audio_engine_publish_graph_v1(engine.get(), &ordered_graph) == AMP_AUDIO_OK_V1,
          "ordered graph publication failed");
  const auto ordered = render(engine.get(), 1U, 1U);
  require(ordered.samples[0][0] == 1.0F, "clip array order was not the summing order");

  std::array<AmpRenderClipV1, 2U> cancelling_clips{
      clip(16U, unit_hash, 0, 0U, 1U), clip(17U, negative_unit_hash, 0, 0U, 1U)};
  const auto cancelling_track =
      track(cancelling_clips.data(), static_cast<std::uint32_t>(cancelling_clips.size()));
  const auto cancelling_graph = graph(&cancelling_track, 1U, 2U);
  require(amp_audio_engine_publish_graph_v1(engine.get(), &cancelling_graph) == AMP_AUDIO_OK_V1,
          "cancelling graph publication failed");
  const auto cancelling = render(engine.get(), 1U, 1U, 4.0F);
  require(cancelling.samples[0][0] == 0.0F, "cancelling graph output was not zero");
  require(cancelling.status.silence == 1U, "silence flag ignored final summation");
}

void test_multitrack_master_equals_selected_stems() {
  auto master_engine = create_engine();
  auto tone_engine = create_engine();
  auto impulse_engine = create_engine();
  const auto tone_hash = hash(20U);
  const auto impulse_hash = hash(21U);
  const std::vector<float> tone{0.125F, -0.125F, 0.125F, -0.125F};
  const std::vector<float> impulse{0.25F, 0.0F, 0.0F, -0.25F};
  for (auto *engine : {master_engine.get(), tone_engine.get(), impulse_engine.get()}) {
    register_asset(engine, tone_hash, {tone});
    register_asset(engine, impulse_hash, {impulse});
  }

  auto tone_clip = clip(20U, tone_hash, 0, 0U, tone.size());
  auto impulse_clip = clip(21U, impulse_hash, 2, 0U, impulse.size());
  auto tone_track = track(&tone_clip, 1U);
  auto impulse_track = track(&impulse_clip, 1U);
  set_uuid(tone_track.track_uuid, 20U);
  set_uuid(impulse_track.track_uuid, 21U);
  const std::array<AmpRenderTrackV1, 2U> master_tracks{tone_track, impulse_track};
  const auto master_graph =
      graph(master_tracks.data(), static_cast<std::uint32_t>(master_tracks.size()), 1U);
  require(amp_audio_engine_publish_graph_v1(master_engine.get(), &master_graph) ==
              AMP_AUDIO_OK_V1,
          "multitrack master graph publication failed");
  const auto tone_graph = graph(&tone_track, 1U, 1U);
  require(amp_audio_engine_publish_graph_v1(tone_engine.get(), &tone_graph) == AMP_AUDIO_OK_V1,
          "tone stem graph publication failed");
  const auto impulse_graph = graph(&impulse_track, 1U, 1U);
  require(amp_audio_engine_publish_graph_v1(impulse_engine.get(), &impulse_graph) ==
              AMP_AUDIO_OK_V1,
          "impulse stem graph publication failed");

  const auto master = render(master_engine.get(), 1U, 6U);
  const auto tone_stem = render(tone_engine.get(), 1U, 6U);
  const auto impulse_stem = render(impulse_engine.get(), 1U, 6U);
  for (std::size_t frame = 0U; frame < master.samples[0].size(); ++frame) {
    require(master.samples[0][frame] ==
                tone_stem.samples[0][frame] + impulse_stem.samples[0][frame],
            "multitrack master did not equal the ordered stem sum");
  }
  require(tone_stem.samples[0][0] == 0.125F && tone_stem.samples[0][4] == 0.0F,
          "tone stem selection leaked or shifted samples");
  require(impulse_stem.samples[0][0] == 0.0F && impulse_stem.samples[0][2] == 0.25F,
          "impulse stem selection leaked or shifted samples");
}

void test_every_output_plane_is_initialized() {
  auto engine = create_engine(2U);
  std::array<float, 4U> left{9.0F, 9.0F, 9.0F, 9.0F};
  std::array<float, 4U> right{-9.0F, -9.0F, -9.0F, -9.0F};
  float *planes[]{left.data(), right.data()};
  const AmpProcessBlockV1 block{planes, 2U, 4U, 0, 0U, 0U, 0U, 0U};
  const auto status = amp_audio_engine_process_v1(engine.get(), &block);
  require(status.rendered_frames == 4U, "empty valid graph did not render exact frame count");
  for (std::size_t index = 0U; index < left.size(); ++index) {
    require(left[index] == 0.0F && right[index] == 0.0F,
            "valid output planes were not fully initialized");
  }
}

void test_transport_loop() {
  auto engine = create_engine();
  const auto asset_hash = hash(7U);
  register_asset(engine.get(), asset_hash, {{0.0F, 1.0F, 2.0F, 3.0F}});
  auto source_clip = clip(8U, asset_hash, 0, 0U, 4U);
  const auto source_track = track(&source_clip, 1U);
  auto source_graph = graph(&source_track, 1U, 1U, 1, true);
  source_graph.loop_enabled = 1U;
  source_graph.loop_start = 1;
  source_graph.loop_duration = 2U;
  require(amp_audio_engine_publish_graph_v1(engine.get(), &source_graph) == AMP_AUDIO_OK_V1,
          "loop graph publication failed");
  const auto result = render(engine.get(), 1U, 5U);
  const std::array<float, 5U> expected{1.0F, 2.0F, 1.0F, 2.0F, 1.0F};
  for (std::size_t index = 0U; index < expected.size(); ++index) {
    require(result.samples[0][index] == expected[index], "loop transport mismatch");
  }

  const auto wide_position_hash = hash(15U);
  register_asset(engine.get(), wide_position_hash,
                 {{0.0F, 1.0F, 2.0F, 3.0F, 4.0F, 5.0F, 6.0F, 7.0F, 8.0F, 9.0F}});
  auto wide_position_clip = clip(18U, wide_position_hash, -100, 0U, 10U);
  const auto wide_position_track = track(&wide_position_clip, 1U);
  auto wide_position_graph =
      graph(&wide_position_track, 1U, 2U, std::numeric_limits<std::int64_t>::max(), true);
  wide_position_graph.loop_enabled = 1U;
  wide_position_graph.loop_start = -100;
  wide_position_graph.loop_duration = 10U;
  require(amp_audio_engine_publish_graph_v1(engine.get(), &wide_position_graph) ==
              AMP_AUDIO_OK_V1,
          "wide-position loop graph publication failed");
  const auto normalized = render(engine.get(), 1U, 1U);
  require(normalized.samples[0][0] == 7.0F,
          "wide-position loop normalization was not overflow-safe");
}

void test_bounded_transport_commands_at_block_boundaries() {
  auto engine = create_engine();
  const auto asset_hash = hash(19U);
  register_asset(engine.get(), asset_hash,
                 {{0.0F, 1.0F, 2.0F, 3.0F, 4.0F, 5.0F, 6.0F, 7.0F}});
  auto source_clip = clip(20U, asset_hash, 0, 0U, 8U);
  publish_single_clip(engine.get(), source_clip, 1U, 0, false);

  const AmpTransportCommandV1 play{2U, AMP_TRANSPORT_PLAY_V1, 0, 0U, 0, 0U};
  require(amp_audio_engine_submit_transport_v1(engine.get(), &play) == AMP_AUDIO_OK_V1,
          "play command submission failed");
  const auto first = render(engine.get(), 1U, 2U);
  require(first.samples[0][0] == 0.0F && first.samples[0][1] == 1.0F,
          "play was not applied at the next block boundary");
  require(first.status.acknowledged_transport_sequence == 2U,
          "play acknowledgement was not returned");

  const AmpTransportCommandV1 pause{3U, AMP_TRANSPORT_PAUSE_V1, 0, 0U, 0, 0U};
  require(amp_audio_engine_submit_transport_v1(engine.get(), &pause) == AMP_AUDIO_OK_V1,
          "pause command submission failed");
  const auto paused = render(engine.get(), 1U, 2U);
  require(paused.status.silence == 1U && paused.status.acknowledged_transport_sequence == 3U,
          "pause was not applied at the next block boundary");

  const AmpTransportCommandV1 seek{4U, AMP_TRANSPORT_SEEK_V1, 4, 0U, 0, 0U};
  const AmpTransportCommandV1 resume{5U, AMP_TRANSPORT_PLAY_V1, 0, 0U, 0, 0U};
  require(amp_audio_engine_submit_transport_v1(engine.get(), &seek) == AMP_AUDIO_OK_V1 &&
              amp_audio_engine_submit_transport_v1(engine.get(), &resume) == AMP_AUDIO_OK_V1,
          "seek/resume command submission failed");
  const auto resumed = render(engine.get(), 1U, 2U);
  require(resumed.samples[0][0] == 4.0F && resumed.samples[0][1] == 5.0F &&
              resumed.status.acknowledged_transport_sequence == 5U,
          "seek/resume ordering was not preserved");

  const AmpTransportCommandV1 set_loop{6U, AMP_TRANSPORT_SET_LOOP_V1, 0, 1U, 2, 2U};
  const AmpTransportCommandV1 seek_loop{7U, AMP_TRANSPORT_SEEK_V1, 3, 0U, 0, 0U};
  require(amp_audio_engine_submit_transport_v1(engine.get(), &set_loop) == AMP_AUDIO_OK_V1 &&
              amp_audio_engine_submit_transport_v1(engine.get(), &seek_loop) == AMP_AUDIO_OK_V1,
          "loop command submission failed");
  const auto looped = render(engine.get(), 1U, 4U);
  const std::array<float, 4U> expected{3.0F, 2.0F, 3.0F, 2.0F};
  require(looped.samples[0] == std::vector<float>(expected.begin(), expected.end()),
          "queued loop transition did not wrap sample-exactly");
  require(looped.status.acknowledged_transport_sequence == 7U,
          "loop transition acknowledgement was not returned");
  require(amp_audio_engine_submit_transport_v1(engine.get(), &seek_loop) ==
              AMP_AUDIO_INVALID_ARGUMENT_V1,
          "stale transport sequence was accepted");
}

void test_transport_queue_overflow_is_explicit_and_recoverable() {
  auto engine = create_engine();
  const auto asset_hash = hash(21U);
  register_asset(engine.get(), asset_hash, {{1.0F, 1.0F}});
  auto source_clip = clip(22U, asset_hash, 0, 0U, 2U);
  publish_single_clip(engine.get(), source_clip, 1U, 0, false);

  for (std::uint64_t sequence = 2U; sequence < 66U; ++sequence) {
    const AmpTransportCommandV1 command{
        sequence, sequence % 2U == 0U ? AMP_TRANSPORT_PLAY_V1 : AMP_TRANSPORT_PAUSE_V1,
        0, 0U, 0, 0U};
    require(amp_audio_engine_submit_transport_v1(engine.get(), &command) == AMP_AUDIO_OK_V1,
            "bounded transport queue rejected an in-capacity command");
  }
  const AmpTransportCommandV1 overflow{66U, AMP_TRANSPORT_PLAY_V1, 0, 0U, 0, 0U};
  require(amp_audio_engine_submit_transport_v1(engine.get(), &overflow) ==
              AMP_AUDIO_BUFFER_TOO_SMALL_V1,
          "full transport queue did not return explicit backpressure");

  const auto drained = render(engine.get(), 1U, 1U);
  require(drained.status.acknowledged_transport_sequence == 65U &&
              drained.status.silence == 1U,
          "transport queue did not drain in monotonic order");
  require(amp_audio_engine_submit_transport_v1(engine.get(), &overflow) == AMP_AUDIO_OK_V1,
          "transport queue did not recover after callback consumption");
}

void test_publication_acknowledgement_and_reclamation() {
  auto engine = create_engine();
  const auto asset_hash = hash(8U);
  register_asset(engine.get(), asset_hash, {{1.0F, 1.0F, 1.0F, 1.0F}});
  auto source_clip = clip(9U, asset_hash, 0, 0U, 4U);
  publish_single_clip(engine.get(), source_clip, 5U);
  const auto first = render(engine.get(), 1U, 1U);
  require(first.status.acknowledged_publication_sequence == 5U,
          "first publication was not acknowledged");

  publish_single_clip(engine.get(), source_clip, 6U, 0, false);
  const auto second = render(engine.get(), 1U, 2U, 17.0F);
  require(second.status.acknowledged_publication_sequence == 6U,
          "replacement publication was not acknowledged");
  require(second.status.acknowledged_transport_sequence == 6U,
          "transport transition was not acknowledged");
  require(second.status.silence == 1U, "paused graph did not report silence");
  require(second.samples[0][0] == 0.0F && second.samples[0][1] == 0.0F,
          "paused graph did not initialize output");
  require(amp_audio_engine_reclaim_v1(engine.get()) == AMP_AUDIO_OK_V1,
          "retired graph reclamation failed");
}

void test_missing_asset_and_invalid_graph() {
  auto engine = create_engine();
  auto missing_clip = clip(10U, hash(99U), 0, 0U, 4U);
  auto missing_track = track(&missing_clip, 1U);
  auto missing_graph = graph(&missing_track, 1U, 1U);
  require(amp_audio_engine_publish_graph_v1(engine.get(), &missing_graph) ==
              AMP_AUDIO_ASSET_MISSING_V1,
          "missing asset was not rejected");

  const auto asset_hash = hash(9U);
  register_asset(engine.get(), asset_hash, {{1.0F, 1.0F, 1.0F, 1.0F}});
  auto invalid_clip = clip(11U, asset_hash, 0, 0U, 4U);
  invalid_clip.has_fade_in = 1U;
  invalid_clip.fade_in = AmpFadeV1{1U, AMP_FADE_LINEAR_AMPLITUDE_V1};
  auto invalid_track = track(&invalid_clip, 1U);
  auto invalid_graph = graph(&invalid_track, 1U, 1U);
  require(amp_audio_engine_publish_graph_v1(engine.get(), &invalid_graph) ==
              AMP_AUDIO_GRAPH_INVALID_V1,
          "one-frame fade was not rejected");
}

void test_callback_allocation_and_free_count_zero() {
  auto engine = create_engine();
  const auto asset_hash = hash(10U);
  register_asset(engine.get(), asset_hash, {{1.0F, 0.5F, 0.25F, 0.0F}});
  auto source_clip = clip(12U, asset_hash, 0, 0U, 4U);
  publish_single_clip(engine.get(), source_clip, 1U);

  // Activate one graph first, then exercise pending exchange and retirement under the trap.
  static_cast<void>(render(engine.get(), 1U, 1U));
  publish_single_clip(engine.get(), source_clip, 2U);

  std::array<float, 4U> output{-1.0F, -1.0F, -1.0F, -1.0F};
  float *planes[]{output.data()};
  const AmpProcessBlockV1 block{planes, 1U, 4U, 0, 0U, 0U, 0U, 0U};

  allocation_probe::allocations.store(0U, std::memory_order_relaxed);
  allocation_probe::frees.store(0U, std::memory_order_relaxed);
  allocation_probe::enabled.store(true, std::memory_order_release);
  const auto status = amp_audio_engine_process_v1(engine.get(), &block);
  allocation_probe::enabled.store(false, std::memory_order_release);

  require(status.rendered_frames == 4U, "allocation-probe render failed");
  require(allocation_probe::allocations.load(std::memory_order_relaxed) == 0U,
          "callback allocated memory");
  require(allocation_probe::frees.load(std::memory_order_relaxed) == 0U,
          "callback freed memory");
}

using TestFunction = void (*)();

struct TestCase final {
  std::string_view name;
  TestFunction function;
};

} // namespace

int main() {
  const std::array<TestCase, 15U> tests{{
      {"config_and_pcm_validation", test_config_and_pcm_validation},
      {"impulse_timing_and_gain", test_impulse_timing_and_gain},
      {"pcm_and_graph_inputs_are_deep_copied", test_pcm_and_graph_inputs_are_deep_copied},
      {"fade_endpoint_vectors", test_fade_endpoint_vectors},
      {"crossfade_endpoint_vectors", test_crossfade_endpoint_vectors},
      {"block_size_and_split_equivalence", test_block_size_and_split_equivalence},
      {"stable_summing_order_and_final_silence", test_stable_summing_order_and_final_silence},
      {"multitrack_master_equals_selected_stems",
       test_multitrack_master_equals_selected_stems},
      {"every_output_plane_is_initialized", test_every_output_plane_is_initialized},
      {"transport_loop", test_transport_loop},
      {"bounded_transport_commands_at_block_boundaries",
       test_bounded_transport_commands_at_block_boundaries},
      {"transport_queue_overflow_is_explicit_and_recoverable",
       test_transport_queue_overflow_is_explicit_and_recoverable},
      {"publication_acknowledgement_and_reclamation",
       test_publication_acknowledgement_and_reclamation},
      {"missing_asset_and_invalid_graph", test_missing_asset_and_invalid_graph},
      {"callback_allocation_and_free_count_zero", test_callback_allocation_and_free_count_zero},
  }};

  std::size_t failures = 0U;
  for (const auto &test : tests) {
    try {
      test.function();
      std::cout << "PASS " << test.name << '\n';
    } catch (const std::exception &error) {
      ++failures;
      std::cerr << "FAIL " << test.name << ": " << error.what() << '\n';
    } catch (...) {
      ++failures;
      std::cerr << "FAIL " << test.name << ": unknown exception\n";
    }
  }
  if (failures != 0U) {
    std::cerr << failures << " native audio-engine test(s) failed\n";
    return 1;
  }
  std::cout << tests.size() << " native audio-engine tests passed\n";
  return 0;
}
