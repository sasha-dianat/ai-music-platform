//! Deterministic, credential-free, network-free mock provider.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
};

use amp_types::{
    CanonicalText, CapabilityId, ContractError, DerivedAssetSink, Determinism, Editability,
    ErrorCode, ExecutionMode, JobState, MediaKind, ProviderAdapter, ProviderCapability,
    ProviderDataPolicy, ProviderDescriptor, ProviderExecutionRequest, ProviderExecutionResult,
    ProviderRightsPolicy, RightAction, Sha256Digest, TrainingUse, hash_canonical,
};

const DESCRIPTOR_DOMAIN_V1: &[u8] = b"amp-provider-descriptor\0v1\0";
const MOCK_FRAMES: u32 = 480;
const MOCK_SAMPLE_RATE: u32 = 48_000;

/// The only executable provider in the Foundation slice.
#[derive(Clone, Debug)]
pub struct LocalMockProvider {
    descriptor: ProviderDescriptor,
    descriptor_hash: Sha256Digest,
}

impl LocalMockProvider {
    /// Builds the pinned, single-capability local descriptor.
    ///
    /// # Errors
    ///
    /// Returns a contract error only if a built-in canonical value cannot be constructed or
    /// encoded, which indicates a programming/configuration defect.
    pub fn new() -> Result<Self, ContractError> {
        let descriptor = ProviderDescriptor {
            provider_id: text("amp.local-mock")?,
            version: text("1")?,
            display_name: text("Local Mock — no model inference/no network")?,
            regions: BTreeSet::new(),
            capabilities: BTreeMap::from([(
                CapabilityId::LocalMockTransform,
                ProviderCapability {
                    input_schema_hash: Sha256Digest::of_bytes(b"amp-local-mock-input-v1"),
                    output_schema_hash: Sha256Digest::of_bytes(b"amp-local-mock-wav-output-v1"),
                    modes: BTreeSet::from([ExecutionMode::Sync]),
                    deterministic: Determinism::Deterministic,
                    editability: Editability::StereoOnly,
                    limits: BTreeMap::from([(text("max_inputs")?, 64)]),
                },
            )]),
            data_policy: ProviderDataPolicy {
                network_used: false,
                retention_seconds: Some(0),
                training_use: TrainingUse::None,
                regions: BTreeSet::new(),
                context_minimized: true,
            },
            rights_policy: ProviderRightsPolicy {
                required_actions: BTreeSet::from([
                    RightAction::PrivateEdit,
                    RightAction::ProviderProcess,
                    RightAction::Transform,
                ]),
                voice_consent_required: false,
                style_pack_required: false,
            },
            local_requirements: BTreeSet::new(),
        };
        let descriptor_hash = hash_canonical(DESCRIPTOR_DOMAIN_V1, &descriptor)
            .map_err(|_| invalid("local_mock.descriptor"))?;
        Ok(Self {
            descriptor,
            descriptor_hash,
        })
    }

    pub const fn descriptor_hash(&self) -> Sha256Digest {
        self.descriptor_hash
    }

    fn validate_request(&self, request: &ProviderExecutionRequest) -> Result<(), ContractError> {
        if request.provider_id != self.descriptor.provider_id
            || request.provider_version != self.descriptor.version
            || request.provider_descriptor_hash != self.descriptor_hash
            || request.capability != CapabilityId::LocalMockTransform
            || request.input_hashes.is_empty()
        {
            return Err(invalid("local_mock.request_binding"));
        }
        if request.network_allowed || !request.allowed_egress_destinations.is_empty() {
            return Err(ContractError::new(
                ErrorCode::RightsDenied,
                "local_mock.egress_denied",
                false,
            ));
        }
        if request.credential_reference.is_some() {
            return Err(ContractError::new(
                ErrorCode::RightsDenied,
                "local_mock.credential_denied",
                false,
            ));
        }
        Ok(())
    }
}

impl ProviderAdapter for LocalMockProvider {
    fn descriptor(&self) -> &ProviderDescriptor {
        &self.descriptor
    }

    fn execute(
        &self,
        request: &ProviderExecutionRequest,
        output: &mut dyn DerivedAssetSink,
    ) -> Result<ProviderExecutionResult, ContractError> {
        self.validate_request(request)?;
        let bytes = deterministic_mock_wav(request);
        let expected_hash = Sha256Digest::of_bytes(&bytes);
        let expected_length = u64::try_from(bytes.len())
            .map_err(|_| ContractError::new(ErrorCode::NumericOverflow, "local_mock.wav", false))?;
        let mut cursor = Cursor::new(bytes);
        let artifact = output.put(&MediaKind::Wav, &mut cursor)?;
        if artifact.content_hash != expected_hash
            || artifact.byte_length != expected_length
            || artifact.media_kind != MediaKind::Wav
        {
            return Err(ContractError::new(
                ErrorCode::IntegrityFailure,
                "local_mock.output_sink",
                false,
            ));
        }

        Ok(ProviderExecutionResult {
            job_id: request.job_id,
            state: JobState::Succeeded,
            outputs: vec![artifact],
            provider_payload_hash: request.provider_payload_hash,
            network_used: false,
        })
    }

    fn cancel(&self, _job_id: amp_types::AiJobId) -> Result<(), ContractError> {
        // Execution is synchronous and bounded. Cancellation is idempotent after completion.
        Ok(())
    }
}

fn deterministic_mock_wav(request: &ProviderExecutionRequest) -> Vec<u8> {
    let data_bytes = MOCK_FRAMES * 2;
    let mut bytes = Vec::with_capacity(44 + data_bytes as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&MOCK_SAMPLE_RATE.to_le_bytes());
    bytes.extend_from_slice(&(MOCK_SAMPLE_RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());

    let mut state = request.seed ^ digest_word(request.provider_payload_hash);
    for hash in &request.input_hashes {
        state = state.rotate_left(13) ^ digest_word(*hash);
        state = state.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    let period = 32_u32 + u32::try_from(state % 65).expect("modulo result fits u32");
    for frame in 0..MOCK_FRAMES {
        let phase = frame % period;
        let half = period / 2;
        let triangle = if phase <= half {
            i32::try_from(phase).expect("phase fits") * 16_000
                / i32::try_from(half.max(1)).expect("half fits")
                - 8_000
        } else {
            8_000
                - i32::try_from(phase - half).expect("phase fits") * 16_000
                    / i32::try_from((period - half).max(1)).expect("period fits")
        };
        let edge = frame.min(MOCK_FRAMES - 1 - frame).min(31);
        let sample = triangle * i32::try_from(edge).expect("edge fits") / 31;
        bytes.extend_from_slice(
            &i16::try_from(sample)
                .expect("bounded mock sample")
                .to_le_bytes(),
        );
    }
    bytes
}

fn digest_word(hash: Sha256Digest) -> u64 {
    let mut bytes = [0_u8; 8];
    bytes.copy_from_slice(&hash.as_bytes()[..8]);
    u64::from_le_bytes(bytes)
}

fn text(value: &'static str) -> Result<CanonicalText, ContractError> {
    CanonicalText::new(value)
}

fn invalid(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::InvalidCommand, path, false)
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, io::Read};

    use amp_types::{
        AiJobId, CanonicalText, ContractError, DerivedAssetSink, JobState, MediaKind,
        PolicyDecisionId, ProviderAdapter, ProviderExecutionRequest, ProviderOutputArtifact,
        Sha256Digest, TraceId,
    };

    use super::LocalMockProvider;

    #[derive(Debug, Default)]
    struct RecordingSink {
        bytes: Vec<u8>,
    }

    impl DerivedAssetSink for RecordingSink {
        fn put(
            &mut self,
            media_kind: &MediaKind,
            bytes: &mut dyn Read,
        ) -> Result<ProviderOutputArtifact, ContractError> {
            self.bytes.clear();
            bytes
                .read_to_end(&mut self.bytes)
                .map_err(|_| ContractError::new(amp_types::ErrorCode::Io, "sink", false))?;
            Ok(ProviderOutputArtifact {
                content_hash: Sha256Digest::of_bytes(&self.bytes),
                byte_length: self.bytes.len() as u64,
                media_kind: media_kind.clone(),
            })
        }
    }

    fn id<T: std::str::FromStr>(suffix: u8) -> T
    where
        T::Err: std::fmt::Debug,
    {
        format!("00000000-0000-0000-0000-{suffix:012}")
            .parse()
            .expect("fixture ID should parse")
    }

    fn request(provider: &LocalMockProvider) -> ProviderExecutionRequest {
        ProviderExecutionRequest {
            job_id: id::<AiJobId>(1),
            trace_id: id::<TraceId>(2),
            provider_id: CanonicalText::new("amp.local-mock").expect("provider ID"),
            provider_version: CanonicalText::new("1").expect("provider version"),
            provider_descriptor_hash: provider.descriptor_hash(),
            capability: amp_types::CapabilityId::LocalMockTransform,
            provider_payload_hash: Sha256Digest::of_bytes(b"payload"),
            input_hashes: vec![Sha256Digest::of_bytes(b"input")],
            policy_decision_id: id::<PolicyDecisionId>(3),
            credential_reference: None,
            network_allowed: false,
            allowed_egress_destinations: BTreeSet::new(),
            seed: 42,
        }
    }

    #[test]
    fn output_is_repeatable_and_only_arrives_through_the_sink() {
        let provider = LocalMockProvider::new().expect("provider should construct");
        let request = request(&provider);
        let mut first_sink = RecordingSink::default();
        let first = provider
            .execute(&request, &mut first_sink)
            .expect("first execution should succeed");
        let mut second_sink = RecordingSink::default();
        let second = provider
            .execute(&request, &mut second_sink)
            .expect("second execution should succeed");
        assert_eq!(first.state, JobState::Succeeded);
        assert!(!first.network_used);
        assert_eq!(first.outputs, second.outputs);
        assert_eq!(first_sink.bytes, second_sink.bytes);
        assert_eq!(&first_sink.bytes[..4], b"RIFF");
        assert_eq!(&first_sink.bytes[8..12], b"WAVE");
    }

    #[test]
    fn denies_network_egress_and_credentials() {
        let provider = LocalMockProvider::new().expect("provider should construct");
        let mut sink = RecordingSink::default();

        let mut network = request(&provider);
        network.network_allowed = true;
        assert!(provider.execute(&network, &mut sink).is_err());

        let mut egress = request(&provider);
        egress
            .allowed_egress_destinations
            .insert(CanonicalText::new("example.invalid").expect("destination"));
        assert!(provider.execute(&egress, &mut sink).is_err());

        let mut credential = request(&provider);
        credential.credential_reference = Some(CanonicalText::new("token").expect("reference"));
        assert!(provider.execute(&credential, &mut sink).is_err());
        assert!(sink.bytes.is_empty());
    }
}
