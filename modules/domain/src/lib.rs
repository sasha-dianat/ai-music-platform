//! Validated, atomic semantic project operations.

use std::collections::BTreeSet;

use amp_types::{
    AssetId, AssetOrigin, Clip, ClipId, CommandGroup, CommandResult, ContractError, Crossfade,
    ErrorCode, FadeEdge, ProjectCommand, ProjectSnapshot, ProjectState, ProvenanceNodeId,
    SampleDuration, SamplePosition, Sequence, SequenceId, Track, TrackId,
};

/// The complete result of applying one validated command group to an immutable snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppliedGroup {
    pub snapshot: ProjectSnapshot,
    pub result: CommandResult,
}

/// Validates and atomically applies a command group to a cloned snapshot.
///
/// The input is never mutated. Any failed command discards the working clone and returns an error.
///
/// # Errors
///
/// Returns a stable contract error for invalid state, stale bases, missing references, overflow,
/// unsupported commands, or a post-command invariant violation.
pub fn apply_group(
    snapshot: &ProjectSnapshot,
    group: &CommandGroup,
) -> Result<AppliedGroup, ContractError> {
    validate_project_state(&snapshot.state)?;
    let actual_hash = snapshot
        .state
        .tree_hash()
        .map_err(|_| error(ErrorCode::IntegrityFailure, "project.tree_hash"))?;
    if actual_hash != snapshot.project_tree_hash {
        return Err(error(
            ErrorCode::IntegrityFailure,
            "project.snapshot.tree_hash",
        ));
    }
    if group.schema_version != 1 || snapshot.state.schema_version != 1 {
        return Err(error(ErrorCode::InvalidSchema, "command.schema_version"));
    }
    if group.project_id != snapshot.state.project_id {
        return Err(error(ErrorCode::TypeMismatch, "command.project_id"));
    }
    if group.expected_revision != snapshot.revision
        || group.expected_tree_hash != snapshot.project_tree_hash
    {
        return Err(error(ErrorCode::StaleBase, "command.expected_base"));
    }
    if group.commands.is_empty() {
        return Err(error(ErrorCode::InvalidCommand, "command.commands"));
    }
    group
        .fingerprint()
        .map_err(|_| error(ErrorCode::InvalidCommand, "command.fingerprint"))?;

    let mut state = snapshot.state.clone();
    let mut inverses = Vec::with_capacity(group.commands.len());
    for command in &group.commands {
        inverses.push(apply_command(&mut state, command)?);
    }
    validate_project_state(&state)?;
    inverses.reverse();

    let revision = snapshot
        .revision
        .checked_add(1)
        .ok_or_else(|| error(ErrorCode::NumericOverflow, "project.revision"))?;
    let tree_hash = state
        .tree_hash()
        .map_err(|_| error(ErrorCode::IntegrityFailure, "project.tree_hash"))?;
    Ok(AppliedGroup {
        snapshot: ProjectSnapshot {
            revision,
            project_tree_hash: tree_hash,
            state,
        },
        result: CommandResult {
            group_id: group.group_id,
            project_id: group.project_id,
            prior_revision: snapshot.revision,
            revision,
            prior_tree_hash: snapshot.project_tree_hash,
            project_tree_hash: tree_hash,
            inverse_commands: inverses,
        },
    })
}

/// Validates the core project graph independently of command application.
///
/// # Errors
///
/// Returns an error for order/map disagreement, dangling or duplicate references, invalid media
/// properties, out-of-range clips/fades, or invalid crossfades.
pub fn validate_project_state(state: &ProjectState) -> Result<(), ContractError> {
    if state.schema_version != 1 {
        return Err(error(ErrorCode::InvalidSchema, "project.schema_version"));
    }
    validate_order(
        &state.sequence_order,
        state.sequences.keys().copied(),
        "sequences",
    )?;

    for (sequence_id, sequence) in &state.sequences {
        if *sequence_id != sequence.sequence_id {
            return Err(error(ErrorCode::TypeMismatch, "sequence.sequence_id"));
        }
        validate_order(
            &sequence.track_order,
            sequence.tracks.keys().copied(),
            "tracks",
        )?;
        let mut sequence_clip_ids = BTreeSet::new();
        for (track_id, track) in &sequence.tracks {
            if *track_id != track.track_id {
                return Err(error(ErrorCode::TypeMismatch, "track.track_id"));
            }
            validate_order(&track.clip_order, track.clips.keys().copied(), "clips")?;
            for (clip_id, clip) in &track.clips {
                if *clip_id != clip.clip_id || !sequence_clip_ids.insert(*clip_id) {
                    return Err(error(ErrorCode::DuplicateId, "clip.clip_id"));
                }
                validate_clip(state, clip)?;
            }
        }
        for (crossfade_id, crossfade) in &sequence.crossfades {
            if *crossfade_id != crossfade.crossfade_id {
                return Err(error(ErrorCode::TypeMismatch, "crossfade.crossfade_id"));
            }
            validate_crossfade(sequence, crossfade)?;
        }
    }

    validate_assets(state)?;
    validate_provenance_nodes(state)?;
    validate_asset_ancestry(state)?;
    validate_provenance_ancestry(state)?;
    Ok(())
}

fn validate_assets(state: &ProjectState) -> Result<(), ContractError> {
    for (asset_id, asset) in &state.assets {
        if *asset_id != asset.asset_id {
            return Err(error(ErrorCode::TypeMismatch, "asset.asset_id"));
        }
        if let Some(properties) = &asset.audio_properties {
            let channels = properties
                .channel_layout
                .channel_count()
                .map_err(|_| error(ErrorCode::InvalidSchema, "asset.channel_layout"))?;
            if properties.channels == 0 || channels != properties.channels {
                return Err(error(ErrorCode::InvalidSchema, "asset.channels"));
            }
        }
        if let AssetOrigin::Derived {
            parent_asset_ids,
            provenance_node_id,
            ..
        } = &asset.origin
        {
            let unique_parents = parent_asset_ids.iter().copied().collect::<BTreeSet<_>>();
            if parent_asset_ids.is_empty() || unique_parents.len() != parent_asset_ids.len() {
                return Err(error(ErrorCode::InvalidSchema, "asset.parents"));
            }
            for parent in parent_asset_ids {
                if *parent == *asset_id || !state.assets.contains_key(parent) {
                    return Err(error(ErrorCode::NotFound, "asset.parent_asset_id"));
                }
            }
            let provenance = state
                .provenance_nodes
                .get(provenance_node_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "asset.provenance_node_id"))?;
            if !provenance.output_hashes.contains(&asset.content_hash) {
                return Err(error(
                    ErrorCode::IntegrityFailure,
                    "asset.provenance_output_hash",
                ));
            }
        }
    }

    Ok(())
}

fn validate_provenance_nodes(state: &ProjectState) -> Result<(), ContractError> {
    for (node_id, node) in &state.provenance_nodes {
        if *node_id != node.node_id {
            return Err(error(ErrorCode::TypeMismatch, "provenance.node_id"));
        }
        let unique_parents = node
            .parent_node_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        if unique_parents.len() != node.parent_node_ids.len() {
            return Err(error(
                ErrorCode::InvalidSchema,
                "provenance.parent_node_ids",
            ));
        }
        for parent in &node.parent_node_ids {
            if *parent == *node_id || !state.provenance_nodes.contains_key(parent) {
                return Err(error(ErrorCode::NotFound, "provenance.parent_node_id"));
            }
        }
        for contribution in &node.source_contributions {
            let source = state
                .assets
                .get(&contribution.asset_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "provenance.source_asset_id"))?;
            if source.content_hash != contribution.asset_hash {
                return Err(error(
                    ErrorCode::IntegrityFailure,
                    "provenance.source_asset_hash",
                ));
            }
        }
    }
    Ok(())
}

fn validate_asset_ancestry(state: &ProjectState) -> Result<(), ContractError> {
    let mut visited = BTreeSet::<AssetId>::new();
    for root in state.assets.keys().copied() {
        let mut active = BTreeSet::new();
        let mut stack = vec![(root, false)];
        while let Some((asset_id, exiting)) = stack.pop() {
            if exiting {
                active.remove(&asset_id);
                visited.insert(asset_id);
                continue;
            }
            if visited.contains(&asset_id) {
                continue;
            }
            if !active.insert(asset_id) {
                return Err(error(ErrorCode::IntegrityFailure, "asset.ancestry_cycle"));
            }
            stack.push((asset_id, true));
            if let AssetOrigin::Derived {
                parent_asset_ids, ..
            } = &state.assets[&asset_id].origin
            {
                stack.extend(
                    parent_asset_ids
                        .iter()
                        .rev()
                        .copied()
                        .map(|parent| (parent, false)),
                );
            }
        }
    }
    Ok(())
}

fn validate_provenance_ancestry(state: &ProjectState) -> Result<(), ContractError> {
    let mut visited = BTreeSet::<ProvenanceNodeId>::new();
    for root in state.provenance_nodes.keys().copied() {
        let mut active = BTreeSet::new();
        let mut stack = vec![(root, false)];
        while let Some((node_id, exiting)) = stack.pop() {
            if exiting {
                active.remove(&node_id);
                visited.insert(node_id);
                continue;
            }
            if visited.contains(&node_id) {
                continue;
            }
            if !active.insert(node_id) {
                return Err(error(
                    ErrorCode::IntegrityFailure,
                    "provenance.ancestry_cycle",
                ));
            }
            stack.push((node_id, true));
            stack.extend(
                state.provenance_nodes[&node_id]
                    .parent_node_ids
                    .iter()
                    .rev()
                    .copied()
                    .map(|parent| (parent, false)),
            );
        }
    }
    Ok(())
}

fn validate_order<T: Copy + Ord>(
    order: &[T],
    keys: impl Iterator<Item = T>,
    path: &'static str,
) -> Result<(), ContractError> {
    let ordered = order.iter().copied().collect::<BTreeSet<_>>();
    let mapped = keys.collect::<BTreeSet<_>>();
    if ordered.len() != order.len() || ordered != mapped {
        return Err(error(ErrorCode::InvalidSchema, path));
    }
    Ok(())
}

fn validate_clip(state: &ProjectState, clip: &Clip) -> Result<(), ContractError> {
    if clip.duration.0 == 0 {
        return Err(error(ErrorCode::ClipOutOfBounds, "clip.duration"));
    }
    timeline_end(clip.timeline_start, clip.duration)?;
    let asset = state
        .assets
        .get(&clip.asset_id)
        .ok_or_else(|| error(ErrorCode::MissingAsset, "clip.asset_id"))?;
    if let Some(properties) = &asset.audio_properties {
        let source_frames = project_samples_to_source_frames_ceil(
            clip.duration,
            state.sample_rate.get(),
            properties.sample_rate.get(),
        )?;
        let source_end = u128::from(clip.source_start.0) + u128::from(source_frames);
        if source_end > u128::from(properties.frame_count.0) {
            return Err(error(ErrorCode::ClipOutOfBounds, "clip.source_range"));
        }
    }
    for (path, fade) in [
        ("clip.fade_in", clip.fade_in),
        ("clip.fade_out", clip.fade_out),
    ] {
        if fade.is_some_and(|value| value.duration.0 > clip.duration.0) {
            return Err(error(ErrorCode::FadeOutOfBounds, path));
        }
    }
    Ok(())
}

fn project_samples_to_source_frames_ceil(
    duration: SampleDuration,
    project_rate: u32,
    source_rate: u32,
) -> Result<u64, ContractError> {
    let numerator = u128::from(duration.0) * u128::from(source_rate);
    let denominator = u128::from(project_rate);
    let frames = numerator
        .checked_add(denominator - 1)
        .ok_or_else(|| error(ErrorCode::NumericOverflow, "clip.source_range"))?
        / denominator;
    u64::try_from(frames).map_err(|_| error(ErrorCode::NumericOverflow, "clip.source_range"))
}

fn timeline_end(start: SamplePosition, duration: SampleDuration) -> Result<i128, ContractError> {
    let end = i128::from(start.0) + i128::from(duration.0);
    if end > i128::from(i64::MAX) {
        return Err(error(ErrorCode::NumericOverflow, "timeline.end"));
    }
    Ok(end)
}

fn validate_crossfade(sequence: &Sequence, crossfade: &Crossfade) -> Result<(), ContractError> {
    if crossfade.left_clip_id == crossfade.right_clip_id || crossfade.duration.0 == 0 {
        return Err(error(ErrorCode::CrossfadeInvalid, "crossfade.clips"));
    }
    let left = find_clip(sequence, crossfade.left_clip_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "crossfade.left_clip_id"))?;
    let right = find_clip(sequence, crossfade.right_clip_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "crossfade.right_clip_id"))?;
    let start = i128::from(crossfade.timeline_start.0);
    let end = timeline_end(crossfade.timeline_start, crossfade.duration)?;
    let left_start = i128::from(left.timeline_start.0);
    let right_start = i128::from(right.timeline_start.0);
    let left_end = timeline_end(left.timeline_start, left.duration)?;
    let right_end = timeline_end(right.timeline_start, right.duration)?;
    if start < left_start.max(right_start) || end > left_end.min(right_end) {
        return Err(error(ErrorCode::CrossfadeInvalid, "crossfade.range"));
    }
    Ok(())
}

fn find_clip(sequence: &Sequence, clip_id: ClipId) -> Option<&Clip> {
    sequence
        .tracks
        .values()
        .find_map(|track| track.clips.get(&clip_id))
}

// The exhaustive match keeps each frozen command and its inverse visible in one review surface.
#[allow(clippy::too_many_lines)]
fn apply_command(
    state: &mut ProjectState,
    command: &ProjectCommand,
) -> Result<ProjectCommand, ContractError> {
    match command {
        ProjectCommand::AddSequence { sequence, index } => {
            if state.sequences.contains_key(&sequence.sequence_id) {
                return Err(error(ErrorCode::DuplicateId, "sequence.sequence_id"));
            }
            insert_at(
                &mut state.sequence_order,
                *index,
                sequence.sequence_id,
                "sequence.index",
            )?;
            state
                .sequences
                .insert(sequence.sequence_id, sequence.clone());
            Ok(ProjectCommand::RemoveSequence {
                sequence_id: sequence.sequence_id,
            })
        }
        ProjectCommand::RemoveSequence { sequence_id } => {
            let index = position(&state.sequence_order, sequence_id, "sequence.sequence_id")?;
            let sequence = state
                .sequences
                .remove(sequence_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "sequence.sequence_id"))?;
            state.sequence_order.remove(index);
            Ok(ProjectCommand::AddSequence {
                sequence,
                index: index_u32(index)?,
            })
        }
        ProjectCommand::AddTrack {
            sequence_id,
            track,
            index,
        } => {
            let sequence = state
                .sequences
                .get_mut(sequence_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "sequence.sequence_id"))?;
            if sequence.tracks.contains_key(&track.track_id) {
                return Err(error(ErrorCode::DuplicateId, "track.track_id"));
            }
            insert_at(
                &mut sequence.track_order,
                *index,
                track.track_id,
                "track.index",
            )?;
            sequence.tracks.insert(track.track_id, track.clone());
            Ok(ProjectCommand::RemoveTrack {
                sequence_id: *sequence_id,
                track_id: track.track_id,
            })
        }
        ProjectCommand::RemoveTrack {
            sequence_id,
            track_id,
        } => {
            let sequence = state
                .sequences
                .get_mut(sequence_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "sequence.sequence_id"))?;
            let index = position(&sequence.track_order, track_id, "track.track_id")?;
            let track = sequence
                .tracks
                .remove(track_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "track.track_id"))?;
            sequence.track_order.remove(index);
            Ok(ProjectCommand::AddTrack {
                sequence_id: *sequence_id,
                track,
                index: index_u32(index)?,
            })
        }
        ProjectCommand::RegisterAsset { asset } => {
            if state.assets.insert(asset.asset_id, asset.clone()).is_some() {
                return Err(error(ErrorCode::DuplicateId, "asset.asset_id"));
            }
            Ok(ProjectCommand::UnregisterAsset {
                asset_id: asset.asset_id,
            })
        }
        ProjectCommand::UnregisterAsset { asset_id } => {
            let asset = state
                .assets
                .remove(asset_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "asset.asset_id"))?;
            Ok(ProjectCommand::RegisterAsset { asset })
        }
        ProjectCommand::InsertClip {
            sequence_id,
            track_id,
            clip,
            index,
        } => {
            let track = track_mut(state, *sequence_id, *track_id)?;
            if track.clips.contains_key(&clip.clip_id) {
                return Err(error(ErrorCode::DuplicateId, "clip.clip_id"));
            }
            insert_at(&mut track.clip_order, *index, clip.clip_id, "clip.index")?;
            track.clips.insert(clip.clip_id, clip.clone());
            Ok(ProjectCommand::RemoveClip {
                sequence_id: *sequence_id,
                track_id: *track_id,
                clip_id: clip.clip_id,
            })
        }
        ProjectCommand::RemoveClip {
            sequence_id,
            track_id,
            clip_id,
        } => {
            let track = track_mut(state, *sequence_id, *track_id)?;
            let index = position(&track.clip_order, clip_id, "clip.clip_id")?;
            let clip = track
                .clips
                .remove(clip_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "clip.clip_id"))?;
            track.clip_order.remove(index);
            Ok(ProjectCommand::InsertClip {
                sequence_id: *sequence_id,
                track_id: *track_id,
                clip,
                index: index_u32(index)?,
            })
        }
        ProjectCommand::MoveClip {
            sequence_id,
            clip_id,
            from_track_id,
            to_track_id,
            timeline_start,
            index,
        } => move_clip(
            state,
            *sequence_id,
            *clip_id,
            *from_track_id,
            *to_track_id,
            *timeline_start,
            *index,
        ),
        ProjectCommand::TrimClip {
            sequence_id,
            track_id,
            clip_id,
            timeline_start,
            source_start,
            duration,
        } => {
            let clip = clip_mut(state, *sequence_id, *track_id, *clip_id)?;
            let inverse = ProjectCommand::TrimClip {
                sequence_id: *sequence_id,
                track_id: *track_id,
                clip_id: *clip_id,
                timeline_start: clip.timeline_start,
                source_start: clip.source_start,
                duration: clip.duration,
            };
            clip.timeline_start = *timeline_start;
            clip.source_start = *source_start;
            clip.duration = *duration;
            Ok(inverse)
        }
        ProjectCommand::SplitClip {
            sequence_id,
            track_id,
            original_clip_id,
            left_clip,
            right_clip,
        } => split_clip(
            state,
            *sequence_id,
            *track_id,
            *original_clip_id,
            left_clip,
            right_clip,
        ),
        ProjectCommand::RestoreSplit {
            sequence_id,
            track_id,
            original_clip,
            left_clip_id,
            right_clip_id,
            index,
        } => restore_split(
            state,
            *sequence_id,
            *track_id,
            original_clip,
            *left_clip_id,
            *right_clip_id,
            *index,
        ),
        ProjectCommand::SetClipGain {
            sequence_id,
            track_id,
            clip_id,
            gain_millidb,
        } => {
            let clip = clip_mut(state, *sequence_id, *track_id, *clip_id)?;
            let previous = clip.gain_millidb;
            clip.gain_millidb = *gain_millidb;
            Ok(ProjectCommand::SetClipGain {
                sequence_id: *sequence_id,
                track_id: *track_id,
                clip_id: *clip_id,
                gain_millidb: previous,
            })
        }
        ProjectCommand::SetClipFade {
            sequence_id,
            track_id,
            clip_id,
            edge,
            fade,
        } => {
            let clip = clip_mut(state, *sequence_id, *track_id, *clip_id)?;
            let previous = match edge {
                FadeEdge::In => std::mem::replace(&mut clip.fade_in, *fade),
                FadeEdge::Out => std::mem::replace(&mut clip.fade_out, *fade),
            };
            Ok(ProjectCommand::SetClipFade {
                sequence_id: *sequence_id,
                track_id: *track_id,
                clip_id: *clip_id,
                edge: *edge,
                fade: previous,
            })
        }
        ProjectCommand::SetClipMuted {
            sequence_id,
            track_id,
            clip_id,
            muted,
        } => {
            let clip = clip_mut(state, *sequence_id, *track_id, *clip_id)?;
            let previous = clip.muted;
            clip.muted = *muted;
            Ok(ProjectCommand::SetClipMuted {
                sequence_id: *sequence_id,
                track_id: *track_id,
                clip_id: *clip_id,
                muted: previous,
            })
        }
        ProjectCommand::PutCrossfade {
            sequence_id,
            crossfade,
        } => {
            let sequence = state
                .sequences
                .get_mut(sequence_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "sequence.sequence_id"))?;
            Ok(
                match sequence
                    .crossfades
                    .insert(crossfade.crossfade_id, crossfade.clone())
                {
                    Some(previous) => ProjectCommand::PutCrossfade {
                        sequence_id: *sequence_id,
                        crossfade: previous,
                    },
                    None => ProjectCommand::RemoveCrossfade {
                        sequence_id: *sequence_id,
                        crossfade_id: crossfade.crossfade_id,
                    },
                },
            )
        }
        ProjectCommand::RemoveCrossfade {
            sequence_id,
            crossfade_id,
        } => {
            let sequence = state
                .sequences
                .get_mut(sequence_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "sequence.sequence_id"))?;
            let crossfade = sequence
                .crossfades
                .remove(crossfade_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "crossfade.crossfade_id"))?;
            Ok(ProjectCommand::PutCrossfade {
                sequence_id: *sequence_id,
                crossfade,
            })
        }
        _ => Err(error(
            ErrorCode::InvalidCommand,
            "command.unsupported_in_wave_1",
        )),
    }
}

fn move_clip(
    state: &mut ProjectState,
    sequence_id: SequenceId,
    clip_id: ClipId,
    from_track_id: TrackId,
    to_track_id: TrackId,
    new_start: SamplePosition,
    new_index: u32,
) -> Result<ProjectCommand, ContractError> {
    let sequence = state
        .sequences
        .get_mut(&sequence_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "sequence.sequence_id"))?;
    let from = sequence
        .tracks
        .get_mut(&from_track_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "track.from_track_id"))?;
    let old_index = position(&from.clip_order, &clip_id, "clip.clip_id")?;
    let mut clip = from
        .clips
        .remove(&clip_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "clip.clip_id"))?;
    from.clip_order.remove(old_index);
    let old_start = clip.timeline_start;
    clip.timeline_start = new_start;

    let to = sequence
        .tracks
        .get_mut(&to_track_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "track.to_track_id"))?;
    if to.clips.contains_key(&clip_id) {
        return Err(error(ErrorCode::DuplicateId, "clip.clip_id"));
    }
    insert_at(&mut to.clip_order, new_index, clip_id, "clip.index")?;
    to.clips.insert(clip_id, clip);
    Ok(ProjectCommand::MoveClip {
        sequence_id,
        clip_id,
        from_track_id: to_track_id,
        to_track_id: from_track_id,
        timeline_start: old_start,
        index: index_u32(old_index)?,
    })
}

fn split_clip(
    state: &mut ProjectState,
    sequence_id: SequenceId,
    track_id: TrackId,
    original_id: ClipId,
    left: &Clip,
    right: &Clip,
) -> Result<ProjectCommand, ContractError> {
    let sequence = state
        .sequences
        .get_mut(&sequence_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "sequence.sequence_id"))?;
    if sequence.crossfades.values().any(|crossfade| {
        crossfade.left_clip_id == original_id || crossfade.right_clip_id == original_id
    }) {
        return Err(error(ErrorCode::CrossfadeInvalid, "split.crossfade"));
    }
    let track = sequence
        .tracks
        .get(&track_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "track.track_id"))?;
    let index = position(&track.clip_order, &original_id, "clip.original_clip_id")?;
    let original = track
        .clips
        .get(&original_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "clip.original_clip_id"))?
        .clone();
    let expected_right_start = timeline_end(original.timeline_start, left.duration)?;
    if left.clip_id == right.clip_id
        || left.clip_id == original_id
        || right.clip_id == original_id
        || left.asset_id != original.asset_id
        || right.asset_id != original.asset_id
        || left.timeline_start != original.timeline_start
        || i128::from(right.timeline_start.0) != expected_right_start
        || left.duration.0.checked_add(right.duration.0) != Some(original.duration.0)
        || left.source_start != original.source_start
        || left.gain_millidb != original.gain_millidb
        || right.gain_millidb != original.gain_millidb
        || left.muted != original.muted
        || right.muted != original.muted
        || left.fade_in != original.fade_in
        || left.fade_out.is_some()
        || right.fade_in.is_some()
        || right.fade_out != original.fade_out
    {
        return Err(error(ErrorCode::InvalidCommand, "split.geometry"));
    }
    let asset = state
        .assets
        .get(&original.asset_id)
        .ok_or_else(|| error(ErrorCode::MissingAsset, "split.asset_id"))?;
    let source_advance = if let Some(properties) = &asset.audio_properties {
        project_samples_to_source_frames_ceil(
            left.duration,
            state.sample_rate.get(),
            properties.sample_rate.get(),
        )?
    } else {
        left.duration.0
    };
    if right.source_start.0
        != original
            .source_start
            .0
            .checked_add(source_advance)
            .ok_or_else(|| error(ErrorCode::NumericOverflow, "split.right_clip.source_start"))?
    {
        return Err(error(ErrorCode::InvalidCommand, "split.source_geometry"));
    }
    let track = state
        .sequences
        .get_mut(&sequence_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "sequence.sequence_id"))?
        .tracks
        .get_mut(&track_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "track.track_id"))?;
    track.clips.remove(&original_id);
    track.clip_order.remove(index);
    track.clip_order.insert(index, right.clip_id);
    track.clip_order.insert(index, left.clip_id);
    track.clips.insert(left.clip_id, left.clone());
    track.clips.insert(right.clip_id, right.clone());
    Ok(ProjectCommand::RestoreSplit {
        sequence_id,
        track_id,
        original_clip: original,
        left_clip_id: left.clip_id,
        right_clip_id: right.clip_id,
        index: index_u32(index)?,
    })
}

fn restore_split(
    state: &mut ProjectState,
    sequence_id: SequenceId,
    track_id: TrackId,
    original: &Clip,
    left_id: ClipId,
    right_id: ClipId,
    index: u32,
) -> Result<ProjectCommand, ContractError> {
    let sequence = state
        .sequences
        .get_mut(&sequence_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "sequence.sequence_id"))?;
    if sequence.crossfades.values().any(|crossfade| {
        [left_id, right_id].contains(&crossfade.left_clip_id)
            || [left_id, right_id].contains(&crossfade.right_clip_id)
    }) {
        return Err(error(
            ErrorCode::CrossfadeInvalid,
            "restore_split.crossfade",
        ));
    }
    let track = sequence
        .tracks
        .get_mut(&track_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "track.track_id"))?;
    let left = track
        .clips
        .remove(&left_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "split.left_clip_id"))?;
    let right = track
        .clips
        .remove(&right_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "split.right_clip_id"))?;
    track
        .clip_order
        .retain(|id| *id != left_id && *id != right_id);
    insert_at(&mut track.clip_order, index, original.clip_id, "clip.index")?;
    if track
        .clips
        .insert(original.clip_id, original.clone())
        .is_some()
    {
        return Err(error(ErrorCode::DuplicateId, "clip.original_clip_id"));
    }
    Ok(ProjectCommand::SplitClip {
        sequence_id,
        track_id,
        original_clip_id: original.clip_id,
        left_clip: left,
        right_clip: right,
    })
}

fn track_mut(
    state: &mut ProjectState,
    sequence_id: SequenceId,
    track_id: TrackId,
) -> Result<&mut Track, ContractError> {
    state
        .sequences
        .get_mut(&sequence_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "sequence.sequence_id"))?
        .tracks
        .get_mut(&track_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "track.track_id"))
}

fn clip_mut(
    state: &mut ProjectState,
    sequence_id: SequenceId,
    track_id: TrackId,
    clip_id: ClipId,
) -> Result<&mut Clip, ContractError> {
    track_mut(state, sequence_id, track_id)?
        .clips
        .get_mut(&clip_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "clip.clip_id"))
}

fn insert_at<T>(
    values: &mut Vec<T>,
    index: u32,
    value: T,
    path: &'static str,
) -> Result<(), ContractError> {
    let index = usize::try_from(index).map_err(|_| error(ErrorCode::NumericOverflow, path))?;
    if index > values.len() {
        return Err(error(ErrorCode::InvalidCommand, path));
    }
    values.insert(index, value);
    Ok(())
}

fn position<T: PartialEq>(
    values: &[T],
    needle: &T,
    path: &'static str,
) -> Result<usize, ContractError> {
    values
        .iter()
        .position(|value| value == needle)
        .ok_or_else(|| error(ErrorCode::NotFound, path))
}

fn index_u32(index: usize) -> Result<u32, ContractError> {
    u32::try_from(index).map_err(|_| error(ErrorCode::NumericOverflow, "index"))
}

fn error(code: ErrorCode, path: &'static str) -> ContractError {
    ContractError::new(code, path, false)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use amp_types::{
        ActorId, Asset, AssetId, CanonicalText, CanonicalValue, CommandGroupId, CommandGroupKind,
        CrossfadeCurve, CrossfadeId, Fade, FadeCurve, FrameCount, GainMilliDb, MediaKind,
        ProjectId, ProvenanceNode, ProvenanceNodeId, SampleRate, Sha256Digest, SourceContribution,
        TraceId, TrackKind,
    };

    use super::*;

    fn id<T: std::str::FromStr<Err = ContractError>>(suffix: u32) -> T {
        format!("00000000-0000-0000-0000-{suffix:012}")
            .parse()
            .expect("fixed id")
    }

    fn empty_state() -> ProjectState {
        ProjectState {
            schema_version: 1,
            project_id: id::<ProjectId>(1),
            name: amp_types::CanonicalText::new("test").expect("text"),
            sample_rate: SampleRate::new(48_000).expect("rate"),
            sequence_order: Vec::new(),
            sequences: BTreeMap::new(),
            assets: BTreeMap::new(),
            prompt_families: BTreeMap::new(),
            recipes: BTreeMap::new(),
            generations: BTreeMap::new(),
            rights_records: BTreeMap::new(),
            provenance_nodes: BTreeMap::new(),
            opaque_extensions: BTreeMap::new(),
        }
    }

    fn group(snapshot: &ProjectSnapshot, commands: Vec<ProjectCommand>) -> CommandGroup {
        CommandGroup {
            schema_version: 1,
            group_id: id::<CommandGroupId>(2),
            project_id: snapshot.state.project_id,
            actor_id: id::<ActorId>(3),
            trace_id: id::<TraceId>(4),
            expected_revision: snapshot.revision,
            expected_tree_hash: snapshot.project_tree_hash,
            kind: CommandGroupKind::User,
            commands,
        }
    }

    fn provenance_node(
        node_id: ProvenanceNodeId,
        parent_node_ids: Vec<ProvenanceNodeId>,
        source_asset_id: AssetId,
        source_hash: Sha256Digest,
        output_hashes: Vec<Sha256Digest>,
    ) -> ProvenanceNode {
        ProvenanceNode {
            node_id,
            parent_node_ids,
            source_contributions: vec![SourceContribution {
                asset_id: source_asset_id,
                asset_hash: source_hash,
                source_start: FrameCount(0),
                duration: SampleDuration(1),
            }],
            action: CanonicalText::new("transform").expect("text"),
            algorithm_id: CanonicalText::new("amp.test").expect("text"),
            algorithm_version: CanonicalText::new("1").expect("text"),
            recipe_id: None,
            provider_id: None,
            provider_version: None,
            model_id: None,
            parameters: CanonicalValue::Null,
            seed: Some(42),
            redacted_payload_hash: None,
            policy_decision_id: None,
            rights_record_versions: BTreeSet::new(),
            output_hashes,
            network_used: false,
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn derived_assets_require_bound_acyclic_provenance() {
        let source_id = id::<AssetId>(40);
        let derived_id = id::<AssetId>(41);
        let node_id = id::<ProvenanceNodeId>(42);
        let second_node_id = id::<ProvenanceNodeId>(43);
        let source_hash = Sha256Digest::of_bytes(b"source");
        let derived_hash = Sha256Digest::of_bytes(b"derived");
        let mut state = empty_state();
        state.assets.insert(
            source_id,
            Asset {
                asset_id: source_id,
                content_hash: source_hash,
                byte_length: 6,
                media_kind: MediaKind::Wav,
                audio_properties: None,
                source_metadata_hash: None,
                origin: AssetOrigin::Original,
            },
        );
        state.provenance_nodes.insert(
            node_id,
            provenance_node(
                node_id,
                Vec::new(),
                source_id,
                source_hash,
                vec![derived_hash],
            ),
        );
        state.assets.insert(
            derived_id,
            Asset {
                asset_id: derived_id,
                content_hash: derived_hash,
                byte_length: 7,
                media_kind: MediaKind::Wav,
                audio_properties: None,
                source_metadata_hash: None,
                origin: AssetOrigin::Derived {
                    parent_asset_ids: vec![source_id],
                    operation: CanonicalText::new("transform").expect("text"),
                    provenance_node_id: node_id,
                },
            },
        );
        validate_project_state(&state).expect("bound lineage");

        let mut missing_node = state.clone();
        missing_node.provenance_nodes.clear();
        assert_eq!(
            validate_project_state(&missing_node)
                .expect_err("missing node")
                .path,
            "asset.provenance_node_id"
        );

        let mut unbound_output = state.clone();
        unbound_output
            .provenance_nodes
            .get_mut(&node_id)
            .expect("node")
            .output_hashes
            .clear();
        assert_eq!(
            validate_project_state(&unbound_output)
                .expect_err("unbound output")
                .path,
            "asset.provenance_output_hash"
        );

        let mut asset_cycle = state.clone();
        asset_cycle
            .provenance_nodes
            .get_mut(&node_id)
            .expect("node")
            .output_hashes
            .push(source_hash);
        asset_cycle
            .assets
            .get_mut(&source_id)
            .expect("source")
            .origin = AssetOrigin::Derived {
            parent_asset_ids: vec![derived_id],
            operation: CanonicalText::new("cycle").expect("text"),
            provenance_node_id: node_id,
        };
        assert_eq!(
            validate_project_state(&asset_cycle)
                .expect_err("asset cycle")
                .path,
            "asset.ancestry_cycle"
        );

        let mut provenance_cycle = state;
        provenance_cycle.provenance_nodes.insert(
            second_node_id,
            provenance_node(
                second_node_id,
                vec![node_id],
                source_id,
                source_hash,
                Vec::new(),
            ),
        );
        provenance_cycle
            .provenance_nodes
            .get_mut(&node_id)
            .expect("node")
            .parent_node_ids = vec![second_node_id];
        assert_eq!(
            validate_project_state(&provenance_cycle)
                .expect_err("provenance cycle")
                .path,
            "provenance.ancestry_cycle"
        );
    }

    #[test]
    fn rejected_group_does_not_change_input_and_inverse_restores_hash() {
        let state = empty_state();
        let snapshot = ProjectSnapshot {
            revision: 0,
            project_tree_hash: state.tree_hash().expect("hash"),
            state,
        };
        let invalid = group(
            &snapshot,
            vec![ProjectCommand::RemoveSequence {
                sequence_id: id::<SequenceId>(9),
            }],
        );
        assert!(apply_group(&snapshot, &invalid).is_err());
        assert_eq!(snapshot.revision, 0);

        let sequence = Sequence {
            sequence_id: id::<SequenceId>(10),
            name: amp_types::CanonicalText::new("arrangement").expect("text"),
            track_order: Vec::new(),
            tracks: BTreeMap::new(),
            crossfades: BTreeMap::new(),
        };
        let add = group(
            &snapshot,
            vec![ProjectCommand::AddSequence { sequence, index: 0 }],
        );
        let applied = apply_group(&snapshot, &add).expect("add");
        let undo = CommandGroup {
            group_id: id::<CommandGroupId>(11),
            trace_id: id::<TraceId>(12),
            expected_revision: applied.snapshot.revision,
            expected_tree_hash: applied.snapshot.project_tree_hash,
            kind: CommandGroupKind::Undo {
                original_group_id: add.group_id,
            },
            commands: applied.result.inverse_commands.clone(),
            ..add
        };
        let undone = apply_group(&applied.snapshot, &undo).expect("undo");
        assert_eq!(
            undone.snapshot.project_tree_hash,
            snapshot.project_tree_hash
        );
        assert_eq!(undone.snapshot.state, snapshot.state);
        assert_eq!(GainMilliDb::UNITY.get(), 0);
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn edit_group_supports_move_trim_gain_mute_fade_split_and_crossfade() {
        let asset_id = id::<AssetId>(20);
        let moving_id = id::<ClipId>(21);
        let overlap_id = id::<ClipId>(22);
        let left_id = id::<ClipId>(23);
        let right_id = id::<ClipId>(24);
        let first_track_id = id::<TrackId>(25);
        let second_track_id = id::<TrackId>(26);
        let sequence_id = id::<SequenceId>(27);
        let mut state = empty_state();
        state.assets.insert(
            asset_id,
            Asset {
                asset_id,
                content_hash: amp_types::Sha256Digest::of_bytes(b"asset"),
                byte_length: 5,
                media_kind: MediaKind::Wav,
                audio_properties: None,
                source_metadata_hash: None,
                origin: AssetOrigin::Original,
            },
        );
        let moving = Clip {
            clip_id: moving_id,
            asset_id,
            timeline_start: SamplePosition(0),
            source_start: FrameCount(0),
            duration: SampleDuration(1_000),
            gain_millidb: GainMilliDb::UNITY,
            fade_in: None,
            fade_out: None,
            muted: false,
        };
        let overlap = Clip {
            clip_id: overlap_id,
            asset_id,
            timeline_start: SamplePosition(900),
            source_start: FrameCount(0),
            duration: SampleDuration(500),
            gain_millidb: GainMilliDb::UNITY,
            fade_in: None,
            fade_out: None,
            muted: false,
        };
        let first_track = Track {
            track_id: first_track_id,
            name: CanonicalText::new("first").expect("text"),
            kind: TrackKind::Audio,
            clip_order: vec![moving_id],
            clips: BTreeMap::from([(moving_id, moving)]),
            gain_millidb: GainMilliDb::UNITY,
            muted: false,
            opaque_device_state: Vec::new(),
        };
        let second_track = Track {
            track_id: second_track_id,
            name: CanonicalText::new("second").expect("text"),
            kind: TrackKind::Audio,
            clip_order: vec![overlap_id],
            clips: BTreeMap::from([(overlap_id, overlap)]),
            gain_millidb: GainMilliDb::UNITY,
            muted: false,
            opaque_device_state: Vec::new(),
        };
        state.sequence_order.push(sequence_id);
        state.sequences.insert(
            sequence_id,
            Sequence {
                sequence_id,
                name: CanonicalText::new("edits").expect("text"),
                track_order: vec![first_track_id, second_track_id],
                tracks: BTreeMap::from([
                    (first_track_id, first_track),
                    (second_track_id, second_track),
                ]),
                crossfades: BTreeMap::new(),
            },
        );
        let snapshot = ProjectSnapshot {
            revision: 0,
            project_tree_hash: state.tree_hash().expect("hash"),
            state,
        };
        let fade = Fade {
            duration: SampleDuration(20),
            curve: FadeCurve::LinearAmplitudeV1,
        };
        let edited_gain = GainMilliDb::new(-3_000).expect("gain");
        let left = Clip {
            clip_id: left_id,
            asset_id,
            timeline_start: SamplePosition(200),
            source_start: FrameCount(20),
            duration: SampleDuration(300),
            gain_millidb: edited_gain,
            fade_in: Some(fade),
            fade_out: None,
            muted: true,
        };
        let right = Clip {
            clip_id: right_id,
            asset_id,
            timeline_start: SamplePosition(500),
            source_start: FrameCount(320),
            duration: SampleDuration(500),
            gain_millidb: edited_gain,
            fade_in: None,
            fade_out: None,
            muted: true,
        };
        let edit = group(
            &snapshot,
            vec![
                ProjectCommand::MoveClip {
                    sequence_id,
                    clip_id: moving_id,
                    from_track_id: first_track_id,
                    to_track_id: second_track_id,
                    timeline_start: SamplePosition(100),
                    index: 0,
                },
                ProjectCommand::TrimClip {
                    sequence_id,
                    track_id: second_track_id,
                    clip_id: moving_id,
                    timeline_start: SamplePosition(200),
                    source_start: FrameCount(20),
                    duration: SampleDuration(800),
                },
                ProjectCommand::SetClipGain {
                    sequence_id,
                    track_id: second_track_id,
                    clip_id: moving_id,
                    gain_millidb: edited_gain,
                },
                ProjectCommand::SetClipFade {
                    sequence_id,
                    track_id: second_track_id,
                    clip_id: moving_id,
                    edge: FadeEdge::In,
                    fade: Some(fade),
                },
                ProjectCommand::SetClipMuted {
                    sequence_id,
                    track_id: second_track_id,
                    clip_id: moving_id,
                    muted: true,
                },
                ProjectCommand::SplitClip {
                    sequence_id,
                    track_id: second_track_id,
                    original_clip_id: moving_id,
                    left_clip: left,
                    right_clip: right,
                },
                ProjectCommand::PutCrossfade {
                    sequence_id,
                    crossfade: Crossfade {
                        crossfade_id: id::<CrossfadeId>(28),
                        left_clip_id: right_id,
                        right_clip_id: overlap_id,
                        timeline_start: SamplePosition(900),
                        duration: SampleDuration(100),
                        curve: CrossfadeCurve::ComplementaryLinearV1,
                    },
                },
            ],
        );
        let applied = apply_group(&snapshot, &edit).expect("edit group");
        let undo = CommandGroup {
            group_id: id::<CommandGroupId>(29),
            trace_id: id::<TraceId>(30),
            expected_revision: applied.snapshot.revision,
            expected_tree_hash: applied.snapshot.project_tree_hash,
            kind: CommandGroupKind::Undo {
                original_group_id: edit.group_id,
            },
            commands: applied.result.inverse_commands.clone(),
            ..edit
        };
        let restored = apply_group(&applied.snapshot, &undo).expect("inverse group");
        assert_eq!(restored.snapshot.state, snapshot.state);
        assert_eq!(
            restored.snapshot.project_tree_hash,
            snapshot.project_tree_hash
        );
    }
}
