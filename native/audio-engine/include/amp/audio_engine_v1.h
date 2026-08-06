#ifndef AMP_AUDIO_ENGINE_V1_H
#define AMP_AUDIO_ENGINE_V1_H

#include <stddef.h>
#include <stdint.h>

#if defined(_WIN32)
#define AMP_AUDIO_API __declspec(dllexport)
#define AMP_AUDIO_CALL __cdecl
#else
#define AMP_AUDIO_API __attribute__((visibility("default")))
#define AMP_AUDIO_CALL
#endif

#ifdef __cplusplus
extern "C" {
#endif

#define AMP_AUDIO_ABI_V1 1u

typedef struct AmpAudioEngineV1 AmpAudioEngineV1;

typedef enum AmpAudioStatusV1 {
  AMP_AUDIO_OK_V1 = 0,
  AMP_AUDIO_INVALID_ARGUMENT_V1 = 1,
  AMP_AUDIO_INVALID_STATE_V1 = 2,
  AMP_AUDIO_OUT_OF_MEMORY_V1 = 3,
  AMP_AUDIO_GRAPH_INVALID_V1 = 4,
  AMP_AUDIO_ASSET_MISSING_V1 = 5,
  AMP_AUDIO_BUFFER_TOO_SMALL_V1 = 6
} AmpAudioStatusV1;

typedef enum AmpFadeCurveV1 {
  AMP_FADE_LINEAR_AMPLITUDE_V1 = 1,
  AMP_CROSSFADE_COMPLEMENTARY_LINEAR_V1 = 2
} AmpFadeCurveV1;

typedef struct AmpHash256V1 {
  uint8_t bytes[32];
} AmpHash256V1;

typedef struct AmpEngineConfigV1 {
  uint32_t abi_version;
  uint32_t sample_rate;
  uint32_t output_channels;
  uint32_t maximum_block_frames;
  uint32_t maximum_tracks;
  uint32_t maximum_clips;
} AmpEngineConfigV1;

/* Non-RT registration copies planar source samples into engine-owned immutable storage. */
typedef struct AmpPcmAssetV1 {
  AmpHash256V1 content_hash;
  uint32_t sample_rate;
  uint32_t channels;
  uint64_t frame_count;
  const float *const *planar_channels;
} AmpPcmAssetV1;

typedef struct AmpFadeV1 {
  uint64_t duration_frames;
  AmpFadeCurveV1 curve;
} AmpFadeV1;

typedef struct AmpRenderClipV1 {
  uint8_t clip_uuid[16];
  AmpHash256V1 asset_hash;
  int64_t timeline_start;
  uint64_t source_start;
  uint64_t duration_frames;
  int32_t gain_millidb;
  AmpFadeV1 fade_in;
  AmpFadeV1 fade_out;
  uint8_t has_fade_in;
  uint8_t has_fade_out;
  uint8_t muted;
} AmpRenderClipV1;

typedef struct AmpRenderTrackV1 {
  uint8_t track_uuid[16];
  int32_t gain_millidb;
  uint8_t muted;
  const AmpRenderClipV1 *clips;
  uint32_t clip_count;
} AmpRenderTrackV1;

typedef struct AmpRenderCrossfadeV1 {
  uint8_t left_clip_uuid[16];
  uint8_t right_clip_uuid[16];
  int64_t timeline_start;
  uint64_t duration_frames;
  AmpFadeCurveV1 curve;
} AmpRenderCrossfadeV1;

/* Track and clip array order is the normative stable summing order for algorithm v1. */
typedef struct AmpGraphSnapshotV1 {
  uint32_t abi_version;
  uint64_t publication_sequence;
  uint64_t transport_transition_sequence;
  int64_t transport_position;
  uint8_t playing;
  uint8_t loop_enabled;
  int64_t loop_start;
  uint64_t loop_duration;
  const AmpRenderTrackV1 *tracks;
  uint32_t track_count;
  const AmpRenderCrossfadeV1 *crossfades;
  uint32_t crossfade_count;
} AmpGraphSnapshotV1;

typedef struct AmpProcessBlockV1 {
  float *const *output_channels;
  uint32_t output_channel_count;
  uint32_t frames;
  int64_t device_sample_position;
  uint64_t monotonic_host_nanoseconds;
  uint8_t has_device_sample_position;
  uint8_t has_monotonic_host_time;
  uint8_t discontinuity;
} AmpProcessBlockV1;

typedef struct AmpProcessStatusV1 {
  uint32_t rendered_frames;
  uint32_t source_underruns;
  uint8_t silence;
  uint64_t acknowledged_publication_sequence;
  uint64_t acknowledged_transport_sequence;
  int64_t transport_position;
  uint8_t has_transport_position;
} AmpProcessStatusV1;

typedef enum AmpTransportActionV1 {
  AMP_TRANSPORT_PLAY_V1 = 1,
  AMP_TRANSPORT_PAUSE_V1 = 2,
  AMP_TRANSPORT_SEEK_V1 = 3,
  AMP_TRANSPORT_SET_LOOP_V1 = 4
} AmpTransportActionV1;

/* Fixed-size control message consumed at the next render-block boundary. */
typedef struct AmpTransportCommandV1 {
  uint64_t transition_sequence;
  AmpTransportActionV1 action;
  int64_t position;
  uint8_t loop_enabled;
  int64_t loop_start;
  uint64_t loop_duration;
} AmpTransportCommandV1;

/* All functions except amp_audio_engine_process_v1 are control/offline-thread only. */
AMP_AUDIO_API AmpAudioEngineV1 *AMP_AUDIO_CALL
amp_audio_engine_create_v1(const AmpEngineConfigV1 *config,
                           AmpAudioStatusV1 *status_out);

AMP_AUDIO_API void AMP_AUDIO_CALL
amp_audio_engine_destroy_v1(AmpAudioEngineV1 *engine);

AMP_AUDIO_API AmpAudioStatusV1 AMP_AUDIO_CALL
amp_audio_engine_register_pcm_v1(AmpAudioEngineV1 *engine,
                                 const AmpPcmAssetV1 *asset);

/* Copies, validates, allocates, and warms a pending graph on the calling non-RT thread. */
AMP_AUDIO_API AmpAudioStatusV1 AMP_AUDIO_CALL
amp_audio_engine_publish_graph_v1(AmpAudioEngineV1 *engine,
                                  const AmpGraphSnapshotV1 *snapshot);

/*
 * Single-producer non-RT submission into a bounded lock-free queue. Returns BUFFER_TOO_SMALL when
 * the queue is full; it never waits, allocates, or drops an accepted transition.
 */
AMP_AUDIO_API AmpAudioStatusV1 AMP_AUDIO_CALL
amp_audio_engine_submit_transport_v1(AmpAudioEngineV1 *engine,
                                     const AmpTransportCommandV1 *command);

/*
 * Hard RT entrypoint: noexcept behavior, bounded work, and no allocation/free, destruction,
 * lock/wait, I/O, decoder/database/network/model/UI/IPC call, or normal logging. The engine and
 * output buffers must remain alive and exclusive for the call. frames must not exceed the
 * configured maximum. Graph retirement occurs later on a non-RT thread after acknowledgement.
 */
AMP_AUDIO_API AmpProcessStatusV1 AMP_AUDIO_CALL
amp_audio_engine_process_v1(AmpAudioEngineV1 *engine,
                            const AmpProcessBlockV1 *block);

/* Reclaims only snapshots already acknowledged by process; never call from the audio thread. */
AMP_AUDIO_API AmpAudioStatusV1 AMP_AUDIO_CALL
amp_audio_engine_reclaim_v1(AmpAudioEngineV1 *engine);

#ifdef __cplusplus
}
#endif

#endif
