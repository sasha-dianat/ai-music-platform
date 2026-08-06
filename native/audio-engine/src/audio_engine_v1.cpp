#include "amp/audio_engine_v1.h"

#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <limits>
#include <memory>
#include <new>
#include <utility>
#include <vector>

namespace {

constexpr std::uint32_t kMaximumPortableChannels = 64U;
constexpr std::uint32_t kTransportQueueCapacity = 64U;

using HashBytes = std::array<std::uint8_t, 32U>;
using UuidBytes = std::array<std::uint8_t, 16U>;

struct PcmAsset final {
  HashBytes hash{};
  std::uint32_t channels{};
  std::uint64_t frame_count{};
  std::vector<float> planar_samples;

  [[nodiscard]] float sample(const std::uint32_t channel,
                             const std::uint64_t frame) const noexcept {
    const auto channel_offset = static_cast<std::size_t>(channel) *
                                static_cast<std::size_t>(frame_count);
    return planar_samples[channel_offset + static_cast<std::size_t>(frame)];
  }
};

struct CompiledFade final {
  std::vector<float> coefficients;
};

struct CompiledClip final {
  UuidBytes uuid{};
  const PcmAsset *asset{};
  std::int64_t timeline_start{};
  std::int64_t timeline_end{};
  std::uint64_t source_start{};
  std::uint64_t duration_frames{};
  float gain{1.0F};
  bool muted{};
  CompiledFade fade_in;
  CompiledFade fade_out;
  std::int32_t crossfade_index{-1};
  bool crossfade_left{};
};

struct CompiledCrossfade final {
  std::int64_t timeline_start{};
  std::int64_t timeline_end{};
  std::vector<float> left_coefficients;
  std::vector<float> right_coefficients;
};

struct CompiledGraph final {
  std::uint64_t publication_sequence{};
  std::uint64_t transport_transition_sequence{};
  std::int64_t transport_position{};
  std::int64_t loop_start{};
  std::int64_t loop_end{};
  bool playing{};
  bool loop_enabled{};
  std::vector<CompiledClip> clips;
  std::vector<CompiledCrossfade> crossfades;
  CompiledGraph *retired_next{};
};

static_assert(std::atomic<CompiledGraph *>::is_always_lock_free,
              "The hard-RT graph exchange requires lock-free pointer atomics");

[[nodiscard]] HashBytes copy_hash(const AmpHash256V1 &hash) noexcept {
  HashBytes result{};
  std::copy_n(hash.bytes, result.size(), result.begin());
  return result;
}

[[nodiscard]] UuidBytes copy_uuid(const std::uint8_t (&uuid)[16]) noexcept {
  UuidBytes result{};
  std::copy_n(uuid, result.size(), result.begin());
  return result;
}

[[nodiscard]] bool checked_timeline_end(const std::int64_t start,
                                        const std::uint64_t duration,
                                        std::int64_t &end) noexcept {
  if (duration > static_cast<std::uint64_t>(std::numeric_limits<std::int64_t>::max())) {
    return false;
  }
  const auto signed_duration = static_cast<std::int64_t>(duration);
  if (start > std::numeric_limits<std::int64_t>::max() - signed_duration) {
    return false;
  }
  end = start + signed_duration;
  return true;
}

[[nodiscard]] bool checked_source_end(const std::uint64_t start,
                                      const std::uint64_t duration,
                                      std::uint64_t &end) noexcept {
  if (duration > std::numeric_limits<std::uint64_t>::max() - start) {
    return false;
  }
  end = start + duration;
  return true;
}

[[nodiscard]] bool intervals_overlap(const std::int64_t left_start,
                                     const std::int64_t left_end,
                                     const std::int64_t right_start,
                                     const std::int64_t right_end) noexcept {
  return left_start < right_end && right_start < left_end;
}

[[nodiscard]] bool build_fade(const AmpFadeV1 &source,
                              const bool fade_in,
                              const std::uint64_t clip_duration,
                              CompiledFade &destination) {
  if (source.curve != AMP_FADE_LINEAR_AMPLITUDE_V1 || source.duration_frames < 2U ||
      source.duration_frames > clip_duration ||
      source.duration_frames > static_cast<std::uint64_t>(destination.coefficients.max_size())) {
    return false;
  }

  destination.coefficients.resize(static_cast<std::size_t>(source.duration_frames));
  const auto denominator = static_cast<double>(source.duration_frames - 1U);
  for (std::uint64_t index = 0U; index < source.duration_frames; ++index) {
    const auto rising = static_cast<float>(static_cast<double>(index) / denominator);
    destination.coefficients[static_cast<std::size_t>(index)] = fade_in ? rising : 1.0F - rising;
  }
  return true;
}

[[nodiscard]] bool has_fade_crossfade_overlap(const CompiledClip &clip,
                                              const std::int64_t crossfade_start,
                                              const std::int64_t crossfade_end) noexcept {
  if (!clip.fade_in.coefficients.empty()) {
    const auto fade_end = clip.timeline_start +
                          static_cast<std::int64_t>(clip.fade_in.coefficients.size());
    if (intervals_overlap(clip.timeline_start, fade_end, crossfade_start, crossfade_end)) {
      return true;
    }
  }
  if (!clip.fade_out.coefficients.empty()) {
    const auto fade_start = clip.timeline_end -
                            static_cast<std::int64_t>(clip.fade_out.coefficients.size());
    if (intervals_overlap(fade_start, clip.timeline_end, crossfade_start, crossfade_end)) {
      return true;
    }
  }
  return false;
}

[[nodiscard]] std::int32_t find_clip(const std::vector<CompiledClip> &clips,
                                     const UuidBytes &uuid) noexcept {
  for (std::size_t index = 0U; index < clips.size(); ++index) {
    if (clips[index].uuid == uuid) {
      if (index > static_cast<std::size_t>(std::numeric_limits<std::int32_t>::max())) {
        return -1;
      }
      return static_cast<std::int32_t>(index);
    }
  }
  return -1;
}

[[nodiscard]] float millidb_to_amplitude(const std::int32_t millidb) noexcept {
  return static_cast<float>(std::pow(10.0, static_cast<double>(millidb) / 20'000.0));
}

} // namespace

struct AmpAudioEngineV1 final {
  explicit AmpAudioEngineV1(const AmpEngineConfigV1 &source) noexcept : config(source) {}

  AmpEngineConfigV1 config{};
  std::vector<std::unique_ptr<PcmAsset>> assets;
  std::atomic<CompiledGraph *> pending_graph{nullptr};
  std::atomic<CompiledGraph *> retired_graphs{nullptr};
  CompiledGraph *active_graph{};
  std::uint64_t last_publication_sequence{};
  std::uint64_t last_transport_sequence{};
  std::array<AmpTransportCommandV1, kTransportQueueCapacity> transport_commands{};
  std::atomic<std::uint32_t> transport_write_sequence{0U};
  std::atomic<std::uint32_t> transport_read_sequence{0U};

  [[nodiscard]] const PcmAsset *find_asset(const HashBytes &hash) const noexcept {
    for (const auto &asset : assets) {
      if (asset->hash == hash) {
        return asset.get();
      }
    }
    return nullptr;
  }

  void retire_from_callback(CompiledGraph *graph) noexcept {
    if (graph == nullptr) {
      return;
    }
    auto *head = retired_graphs.load(std::memory_order_relaxed);
    do {
      graph->retired_next = head;
    } while (!retired_graphs.compare_exchange_weak(
        head, graph, std::memory_order_release, std::memory_order_relaxed));
  }

  void reclaim_all() noexcept {
    auto *graph = retired_graphs.exchange(nullptr, std::memory_order_acquire);
    while (graph != nullptr) {
      auto *next = graph->retired_next;
      delete graph;
      graph = next;
    }
  }
};

static_assert(std::atomic<std::uint32_t>::is_always_lock_free,
              "The hard-RT transport queue requires lock-free 32-bit atomics");

namespace {

[[nodiscard]] bool valid_config(const AmpEngineConfigV1 &config) noexcept {
  return config.abi_version == AMP_AUDIO_ABI_V1 && config.sample_rate > 0U &&
         config.output_channels > 0U && config.output_channels <= kMaximumPortableChannels &&
         config.maximum_block_frames > 0U && config.maximum_tracks > 0U &&
         config.maximum_clips > 0U &&
         config.maximum_clips <=
             static_cast<std::uint32_t>(std::numeric_limits<std::int32_t>::max());
}

[[nodiscard]] AmpAudioStatusV1 compile_graph(AmpAudioEngineV1 &engine,
                                             const AmpGraphSnapshotV1 &source,
                                             std::unique_ptr<CompiledGraph> &result) {
  if (source.abi_version != AMP_AUDIO_ABI_V1 || source.publication_sequence == 0U ||
      source.publication_sequence <= engine.last_publication_sequence ||
      source.transport_transition_sequence < engine.last_transport_sequence ||
      source.track_count > engine.config.maximum_tracks ||
      source.crossfade_count > engine.config.maximum_clips ||
      (source.track_count > 0U && source.tracks == nullptr) ||
      (source.crossfade_count > 0U && source.crossfades == nullptr)) {
    return AMP_AUDIO_GRAPH_INVALID_V1;
  }

  auto graph = std::make_unique<CompiledGraph>();
  graph->publication_sequence = source.publication_sequence;
  graph->transport_transition_sequence = source.transport_transition_sequence;
  graph->transport_position = source.transport_position;
  graph->playing = source.playing != 0U;
  graph->loop_enabled = source.loop_enabled != 0U;
  graph->loop_start = source.loop_start;

  if (graph->loop_enabled) {
    if (source.loop_duration == 0U ||
        !checked_timeline_end(source.loop_start, source.loop_duration, graph->loop_end)) {
      return AMP_AUDIO_GRAPH_INVALID_V1;
    }
    if (graph->transport_position >= graph->loop_end) {
      const auto distance = static_cast<std::uint64_t>(graph->transport_position) -
                            static_cast<std::uint64_t>(graph->loop_start);
      graph->transport_position = graph->loop_start +
                                  static_cast<std::int64_t>(distance % source.loop_duration);
    }
  }

  std::uint64_t total_clips = 0U;
  for (std::uint32_t track_index = 0U; track_index < source.track_count; ++track_index) {
    const auto &track = source.tracks[track_index];
    if ((track.clip_count > 0U && track.clips == nullptr) ||
        track.clip_count > engine.config.maximum_clips - total_clips) {
      return AMP_AUDIO_GRAPH_INVALID_V1;
    }
    total_clips += track.clip_count;
  }
  graph->clips.reserve(static_cast<std::size_t>(total_clips));
  graph->crossfades.reserve(source.crossfade_count);

  for (std::uint32_t track_index = 0U; track_index < source.track_count; ++track_index) {
    const auto &track = source.tracks[track_index];
    const auto track_gain = millidb_to_amplitude(track.gain_millidb);
    if (!std::isfinite(track_gain)) {
      return AMP_AUDIO_GRAPH_INVALID_V1;
    }

    for (std::uint32_t clip_index = 0U; clip_index < track.clip_count; ++clip_index) {
      const auto &source_clip = track.clips[clip_index];
      CompiledClip clip{};
      clip.uuid = copy_uuid(source_clip.clip_uuid);
      if (find_clip(graph->clips, clip.uuid) >= 0) {
        return AMP_AUDIO_GRAPH_INVALID_V1;
      }

      clip.asset = engine.find_asset(copy_hash(source_clip.asset_hash));
      if (clip.asset == nullptr) {
        return AMP_AUDIO_ASSET_MISSING_V1;
      }
      if (clip.asset->channels != 1U && clip.asset->channels != engine.config.output_channels) {
        return AMP_AUDIO_GRAPH_INVALID_V1;
      }
      if (source_clip.duration_frames == 0U ||
          !checked_timeline_end(source_clip.timeline_start, source_clip.duration_frames,
                                clip.timeline_end)) {
        return AMP_AUDIO_GRAPH_INVALID_V1;
      }
      std::uint64_t source_end = 0U;
      if (!checked_source_end(source_clip.source_start, source_clip.duration_frames, source_end) ||
          source_end > clip.asset->frame_count) {
        return AMP_AUDIO_GRAPH_INVALID_V1;
      }

      const auto clip_gain = millidb_to_amplitude(source_clip.gain_millidb);
      clip.gain = track_gain * clip_gain;
      if (!std::isfinite(clip_gain) || !std::isfinite(clip.gain)) {
        return AMP_AUDIO_GRAPH_INVALID_V1;
      }
      clip.timeline_start = source_clip.timeline_start;
      clip.source_start = source_clip.source_start;
      clip.duration_frames = source_clip.duration_frames;
      clip.muted = track.muted != 0U || source_clip.muted != 0U;

      if (source_clip.has_fade_in != 0U &&
          !build_fade(source_clip.fade_in, true, clip.duration_frames, clip.fade_in)) {
        return AMP_AUDIO_GRAPH_INVALID_V1;
      }
      if (source_clip.has_fade_out != 0U &&
          !build_fade(source_clip.fade_out, false, clip.duration_frames, clip.fade_out)) {
        return AMP_AUDIO_GRAPH_INVALID_V1;
      }

      graph->clips.push_back(std::move(clip));
    }
  }

  for (std::uint32_t crossfade_index = 0U; crossfade_index < source.crossfade_count;
       ++crossfade_index) {
    const auto &source_crossfade = source.crossfades[crossfade_index];
    if (source_crossfade.curve != AMP_CROSSFADE_COMPLEMENTARY_LINEAR_V1 ||
        source_crossfade.duration_frames < 2U ||
        source_crossfade.duration_frames >
            static_cast<std::uint64_t>(std::vector<float>{}.max_size())) {
      return AMP_AUDIO_GRAPH_INVALID_V1;
    }

    const auto left_index = find_clip(graph->clips, copy_uuid(source_crossfade.left_clip_uuid));
    const auto right_index = find_clip(graph->clips, copy_uuid(source_crossfade.right_clip_uuid));
    if (left_index < 0 || right_index < 0 || left_index == right_index) {
      return AMP_AUDIO_GRAPH_INVALID_V1;
    }
    auto &left_clip = graph->clips[static_cast<std::size_t>(left_index)];
    auto &right_clip = graph->clips[static_cast<std::size_t>(right_index)];
    if (left_clip.muted || right_clip.muted || left_clip.crossfade_index >= 0 ||
        right_clip.crossfade_index >= 0) {
      return AMP_AUDIO_GRAPH_INVALID_V1;
    }

    const auto overlap_start = std::max(left_clip.timeline_start, right_clip.timeline_start);
    const auto overlap_end = std::min(left_clip.timeline_end, right_clip.timeline_end);
    std::int64_t declared_end = 0;
    if (overlap_start >= overlap_end || source_crossfade.timeline_start != overlap_start ||
        !checked_timeline_end(source_crossfade.timeline_start,
                              source_crossfade.duration_frames, declared_end) ||
        declared_end != overlap_end ||
        has_fade_crossfade_overlap(left_clip, overlap_start, overlap_end) ||
        has_fade_crossfade_overlap(right_clip, overlap_start, overlap_end)) {
      return AMP_AUDIO_GRAPH_INVALID_V1;
    }

    CompiledCrossfade crossfade{};
    crossfade.timeline_start = overlap_start;
    crossfade.timeline_end = overlap_end;
    crossfade.left_coefficients.resize(
        static_cast<std::size_t>(source_crossfade.duration_frames));
    crossfade.right_coefficients.resize(
        static_cast<std::size_t>(source_crossfade.duration_frames));
    const auto denominator = static_cast<double>(source_crossfade.duration_frames - 1U);
    for (std::uint64_t index = 0U; index < source_crossfade.duration_frames; ++index) {
      const auto right = static_cast<float>(static_cast<double>(index) / denominator);
      crossfade.left_coefficients[static_cast<std::size_t>(index)] = 1.0F - right;
      crossfade.right_coefficients[static_cast<std::size_t>(index)] = right;
    }

    const auto compiled_index = static_cast<std::int32_t>(graph->crossfades.size());
    graph->crossfades.push_back(std::move(crossfade));
    left_clip.crossfade_index = compiled_index;
    left_clip.crossfade_left = true;
    right_clip.crossfade_index = compiled_index;
    right_clip.crossfade_left = false;
  }

  result = std::move(graph);
  return AMP_AUDIO_OK_V1;
}

[[nodiscard]] float clip_envelope(const CompiledGraph &graph,
                                  const CompiledClip &clip,
                                  const std::int64_t position,
                                  const std::uint64_t local_frame) noexcept {
  float envelope = 1.0F;
  if (local_frame < clip.fade_in.coefficients.size()) {
    envelope *= clip.fade_in.coefficients[static_cast<std::size_t>(local_frame)];
  }
  if (!clip.fade_out.coefficients.empty()) {
    const auto fade_start = clip.duration_frames - clip.fade_out.coefficients.size();
    if (local_frame >= fade_start) {
      envelope *= clip.fade_out.coefficients[static_cast<std::size_t>(local_frame - fade_start)];
    }
  }
  if (clip.crossfade_index >= 0) {
    const auto &crossfade = graph.crossfades[static_cast<std::size_t>(clip.crossfade_index)];
    if (position >= crossfade.timeline_start && position < crossfade.timeline_end) {
      const auto crossfade_frame = static_cast<std::size_t>(position - crossfade.timeline_start);
      envelope *= clip.crossfade_left ? crossfade.left_coefficients[crossfade_frame]
                                      : crossfade.right_coefficients[crossfade_frame];
    }
  }
  return envelope;
}

[[nodiscard]] AmpProcessStatusV1 empty_status(const AmpAudioEngineV1 *engine) noexcept {
  AmpProcessStatusV1 status{};
  status.silence = 1U;
  if (engine != nullptr && engine->active_graph != nullptr) {
    status.acknowledged_publication_sequence = engine->active_graph->publication_sequence;
    status.acknowledged_transport_sequence =
        engine->active_graph->transport_transition_sequence;
    status.transport_position = engine->active_graph->transport_position;
    status.has_transport_position = 1U;
  }
  return status;
}

[[nodiscard]] bool valid_transport_command(const AmpTransportCommandV1 &command) noexcept {
  if (command.transition_sequence == 0U) {
    return false;
  }
  switch (command.action) {
  case AMP_TRANSPORT_PLAY_V1:
  case AMP_TRANSPORT_PAUSE_V1:
  case AMP_TRANSPORT_SEEK_V1:
    return true;
  case AMP_TRANSPORT_SET_LOOP_V1: {
    if (command.loop_enabled == 0U) {
      return true;
    }
    std::int64_t loop_end = 0;
    return command.loop_duration > 0U &&
           checked_timeline_end(command.loop_start, command.loop_duration, loop_end);
  }
  default:
    return false;
  }
}

void normalize_loop_position(CompiledGraph &graph) noexcept {
  if (graph.loop_enabled && graph.transport_position >= graph.loop_end) {
    const auto distance = static_cast<std::uint64_t>(graph.transport_position) -
                          static_cast<std::uint64_t>(graph.loop_start);
    const auto duration = static_cast<std::uint64_t>(graph.loop_end - graph.loop_start);
    graph.transport_position = graph.loop_start +
                               static_cast<std::int64_t>(distance % duration);
  }
}

void apply_transport_command(CompiledGraph &graph,
                             const AmpTransportCommandV1 &command) noexcept {
  if (command.transition_sequence <= graph.transport_transition_sequence) {
    return;
  }
  switch (command.action) {
  case AMP_TRANSPORT_PLAY_V1:
    graph.playing = true;
    break;
  case AMP_TRANSPORT_PAUSE_V1:
    graph.playing = false;
    break;
  case AMP_TRANSPORT_SEEK_V1:
    graph.transport_position = command.position;
    normalize_loop_position(graph);
    break;
  case AMP_TRANSPORT_SET_LOOP_V1:
    graph.loop_enabled = command.loop_enabled != 0U;
    graph.loop_start = command.loop_start;
    if (graph.loop_enabled) {
      graph.loop_end = command.loop_start + static_cast<std::int64_t>(command.loop_duration);
      normalize_loop_position(graph);
    }
    break;
  default:
    return;
  }
  graph.transport_transition_sequence = command.transition_sequence;
}

void consume_transport_commands(AmpAudioEngineV1 &engine, CompiledGraph &graph) noexcept {
  auto read = engine.transport_read_sequence.load(std::memory_order_relaxed);
  const auto write = engine.transport_write_sequence.load(std::memory_order_acquire);
  while (read != write) {
    apply_transport_command(graph,
                            engine.transport_commands[read % kTransportQueueCapacity]);
    ++read;
  }
  engine.transport_read_sequence.store(read, std::memory_order_release);
}

} // namespace

extern "C" AMP_AUDIO_API AmpAudioEngineV1 *AMP_AUDIO_CALL
amp_audio_engine_create_v1(const AmpEngineConfigV1 *config, AmpAudioStatusV1 *status_out) {
  if (status_out != nullptr) {
    *status_out = AMP_AUDIO_INVALID_ARGUMENT_V1;
  }
  if (config == nullptr || status_out == nullptr || !valid_config(*config)) {
    return nullptr;
  }
  try {
    auto *engine = new AmpAudioEngineV1(*config);
    *status_out = AMP_AUDIO_OK_V1;
    return engine;
  } catch (const std::bad_alloc &) {
    *status_out = AMP_AUDIO_OUT_OF_MEMORY_V1;
  } catch (...) {
    *status_out = AMP_AUDIO_INVALID_STATE_V1;
  }
  return nullptr;
}

extern "C" AMP_AUDIO_API void AMP_AUDIO_CALL
amp_audio_engine_destroy_v1(AmpAudioEngineV1 *engine) {
  if (engine == nullptr) {
    return;
  }
  auto *pending = engine->pending_graph.exchange(nullptr, std::memory_order_acquire);
  delete pending;
  engine->reclaim_all();
  delete engine->active_graph;
  engine->active_graph = nullptr;
  delete engine;
}

extern "C" AMP_AUDIO_API AmpAudioStatusV1 AMP_AUDIO_CALL
amp_audio_engine_register_pcm_v1(AmpAudioEngineV1 *engine, const AmpPcmAssetV1 *asset) {
  if (engine == nullptr || asset == nullptr || asset->sample_rate != engine->config.sample_rate ||
      asset->channels == 0U || asset->channels > kMaximumPortableChannels ||
      (asset->channels != 1U && asset->channels != engine->config.output_channels) ||
      asset->frame_count == 0U || asset->planar_channels == nullptr) {
    return AMP_AUDIO_INVALID_ARGUMENT_V1;
  }

  try {
    const auto hash = copy_hash(asset->content_hash);
    if (engine->find_asset(hash) != nullptr) {
      return AMP_AUDIO_INVALID_STATE_V1;
    }
    if (asset->frame_count > static_cast<std::uint64_t>(std::numeric_limits<std::size_t>::max()) ||
        static_cast<std::size_t>(asset->frame_count) >
            std::vector<float>{}.max_size() / asset->channels) {
      return AMP_AUDIO_OUT_OF_MEMORY_V1;
    }

    auto copy = std::make_unique<PcmAsset>();
    copy->hash = hash;
    copy->channels = asset->channels;
    copy->frame_count = asset->frame_count;
    const auto sample_count = static_cast<std::size_t>(asset->frame_count) * asset->channels;
    copy->planar_samples.resize(sample_count);
    for (std::uint32_t channel = 0U; channel < asset->channels; ++channel) {
      if (asset->planar_channels[channel] == nullptr) {
        return AMP_AUDIO_INVALID_ARGUMENT_V1;
      }
      const auto destination_offset = static_cast<std::size_t>(channel) *
                                      static_cast<std::size_t>(asset->frame_count);
      for (std::uint64_t frame = 0U; frame < asset->frame_count; ++frame) {
        const auto sample = asset->planar_channels[channel][frame];
        if (!std::isfinite(sample)) {
          return AMP_AUDIO_INVALID_ARGUMENT_V1;
        }
        copy->planar_samples[destination_offset + static_cast<std::size_t>(frame)] = sample;
      }
    }
    engine->assets.push_back(std::move(copy));
    return AMP_AUDIO_OK_V1;
  } catch (const std::bad_alloc &) {
    return AMP_AUDIO_OUT_OF_MEMORY_V1;
  } catch (...) {
    return AMP_AUDIO_INVALID_STATE_V1;
  }
}

extern "C" AMP_AUDIO_API AmpAudioStatusV1 AMP_AUDIO_CALL
amp_audio_engine_publish_graph_v1(AmpAudioEngineV1 *engine,
                                  const AmpGraphSnapshotV1 *snapshot) {
  if (engine == nullptr || snapshot == nullptr) {
    return AMP_AUDIO_INVALID_ARGUMENT_V1;
  }
  try {
    std::unique_ptr<CompiledGraph> compiled;
    const auto status = compile_graph(*engine, *snapshot, compiled);
    if (status != AMP_AUDIO_OK_V1) {
      return status;
    }
    engine->last_publication_sequence = compiled->publication_sequence;
    engine->last_transport_sequence = compiled->transport_transition_sequence;
    auto *replaced = engine->pending_graph.exchange(compiled.release(), std::memory_order_acq_rel);
    delete replaced;
    return AMP_AUDIO_OK_V1;
  } catch (const std::bad_alloc &) {
    return AMP_AUDIO_OUT_OF_MEMORY_V1;
  } catch (...) {
    return AMP_AUDIO_INVALID_STATE_V1;
  }
}

extern "C" AMP_AUDIO_API AmpAudioStatusV1 AMP_AUDIO_CALL
amp_audio_engine_submit_transport_v1(AmpAudioEngineV1 *engine,
                                     const AmpTransportCommandV1 *command) {
  if (engine == nullptr || command == nullptr || !valid_transport_command(*command) ||
      command->transition_sequence <= engine->last_transport_sequence ||
      engine->last_publication_sequence == 0U) {
    return AMP_AUDIO_INVALID_ARGUMENT_V1;
  }
  const auto write = engine->transport_write_sequence.load(std::memory_order_relaxed);
  const auto read = engine->transport_read_sequence.load(std::memory_order_acquire);
  if (write - read >= kTransportQueueCapacity) {
    return AMP_AUDIO_BUFFER_TOO_SMALL_V1;
  }
  engine->transport_commands[write % kTransportQueueCapacity] = *command;
  engine->transport_write_sequence.store(write + 1U, std::memory_order_release);
  engine->last_transport_sequence = command->transition_sequence;
  return AMP_AUDIO_OK_V1;
}

extern "C" AMP_AUDIO_API AmpProcessStatusV1 AMP_AUDIO_CALL
amp_audio_engine_process_v1(AmpAudioEngineV1 *engine, const AmpProcessBlockV1 *block) {
  auto status = empty_status(engine);
  if (engine == nullptr || block == nullptr || block->frames == 0U ||
      block->frames > engine->config.maximum_block_frames ||
      block->output_channel_count != engine->config.output_channels ||
      block->output_channels == nullptr) {
    return status;
  }
  for (std::uint32_t channel = 0U; channel < engine->config.output_channels; ++channel) {
    if (block->output_channels[channel] == nullptr) {
      return status;
    }
  }
  for (std::uint32_t channel = 0U; channel < engine->config.output_channels; ++channel) {
    std::fill_n(block->output_channels[channel], block->frames, 0.0F);
  }

  if (auto *published = engine->pending_graph.exchange(nullptr, std::memory_order_acquire);
      published != nullptr) {
    auto *retired = engine->active_graph;
    engine->active_graph = published;
    engine->retire_from_callback(retired);
  }

  auto *graph = engine->active_graph;
  status.rendered_frames = block->frames;
  status.silence = 1U;
  if (graph == nullptr) {
    return status;
  }
  consume_transport_commands(*engine, *graph);
  status.acknowledged_publication_sequence = graph->publication_sequence;
  status.acknowledged_transport_sequence = graph->transport_transition_sequence;
  status.transport_position = graph->transport_position;
  status.has_transport_position = 1U;
  if (!graph->playing) {
    return status;
  }

  for (std::uint32_t output_frame = 0U; output_frame < block->frames; ++output_frame) {
    const auto position = graph->transport_position;
    for (const auto &clip : graph->clips) {
      if (clip.muted || position < clip.timeline_start || position >= clip.timeline_end) {
        continue;
      }
      const auto local_frame = static_cast<std::uint64_t>(position - clip.timeline_start);
      const auto source_frame = clip.source_start + local_frame;
      const auto gain = clip.gain * clip_envelope(*graph, clip, position, local_frame);
      for (std::uint32_t channel = 0U; channel < engine->config.output_channels; ++channel) {
        const auto asset_channel = clip.asset->channels == 1U ? 0U : channel;
        const auto value = clip.asset->sample(asset_channel, source_frame) * gain;
        block->output_channels[channel][output_frame] += value;
      }
    }

    for (std::uint32_t channel = 0U; channel < engine->config.output_channels; ++channel) {
      if (block->output_channels[channel][output_frame] != 0.0F) {
        status.silence = 0U;
      }
    }

    if (graph->transport_position == std::numeric_limits<std::int64_t>::max()) {
      graph->playing = false;
    } else {
      ++graph->transport_position;
      if (graph->loop_enabled && graph->transport_position >= graph->loop_end) {
        graph->transport_position = graph->loop_start;
      }
    }
  }
  status.transport_position = graph->transport_position;
  return status;
}

extern "C" AMP_AUDIO_API AmpAudioStatusV1 AMP_AUDIO_CALL
amp_audio_engine_reclaim_v1(AmpAudioEngineV1 *engine) {
  if (engine == nullptr) {
    return AMP_AUDIO_INVALID_ARGUMENT_V1;
  }
  engine->reclaim_all();
  return AMP_AUDIO_OK_V1;
}
