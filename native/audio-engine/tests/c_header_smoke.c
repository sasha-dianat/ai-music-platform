#include "amp/audio_engine_v1.h"

_Static_assert(AMP_AUDIO_ABI_V1 == 1u, "unexpected audio ABI version");

AmpAudioStatusV1 amp_audio_engine_c_header_smoke(void) {
  AmpEngineConfigV1 config = {0};
  config.abi_version = AMP_AUDIO_ABI_V1;
  return config.abi_version == 1u ? AMP_AUDIO_OK_V1 : AMP_AUDIO_INVALID_ARGUMENT_V1;
}
