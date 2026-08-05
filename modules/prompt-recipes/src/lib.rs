//! Prompt-family, revision, and recipe validation services.
//!
//! Revisions and recipes are value objects. This crate only adds them by returning a new
//! collection; it never edits an existing revision in place.

use std::collections::{BTreeMap, BTreeSet};

use amp_types::{
    AssetId, CanonicalValue, CapabilityId, ContractError, ErrorCode, PromptFamily, PromptRevision,
    Recipe, RecipeId, VariableType, canonical_json,
};

/// Validates the complete immutable revision graph and its declared ordering.
///
/// # Errors
///
/// Returns a contract error for an empty family, mismatched IDs, duplicate/order omissions,
/// dangling or forward parents, or invalid prompt-variable declarations.
pub fn validate_prompt_family(family: &PromptFamily) -> Result<(), ContractError> {
    if family.name.as_str().is_empty() || family.revisions.is_empty() {
        return Err(invalid_schema("prompt_family.empty"));
    }

    let ordered = family
        .revision_order
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    let stored = family.revisions.keys().copied().collect::<BTreeSet<_>>();
    if ordered.len() != family.revision_order.len() || ordered != stored {
        return Err(invalid_schema("prompt_family.revision_order"));
    }

    let mut seen = BTreeSet::new();
    let mut root_count = 0_u32;
    for revision_id in &family.revision_order {
        let revision = family
            .revisions
            .get(revision_id)
            .ok_or_else(|| invalid_schema("prompt_family.revision"))?;
        if revision.revision_id != *revision_id || revision.family_id != family.family_id {
            return Err(invalid_schema("prompt_revision.identity"));
        }
        match revision.parent_revision_id {
            Some(parent) if seen.contains(&parent) => {}
            Some(_) => return Err(invalid_schema("prompt_revision.parent")),
            None => root_count = root_count.saturating_add(1),
        }
        validate_revision_variables(revision)?;
        seen.insert(*revision_id);
    }

    if root_count != 1 {
        return Err(invalid_schema("prompt_family.root_count"));
    }
    Ok(())
}

/// Returns a new family containing `revision`; existing revisions remain byte-for-byte values.
///
/// # Errors
///
/// Returns a contract error when the family is invalid, the ID already exists, or the new
/// revision does not extend an existing revision in the same family.
pub fn append_revision(
    family: &PromptFamily,
    revision: PromptRevision,
) -> Result<PromptFamily, ContractError> {
    validate_prompt_family(family)?;
    if revision.family_id != family.family_id
        || family.revisions.contains_key(&revision.revision_id)
        || !matches!(
            revision.parent_revision_id,
            Some(parent) if family.revisions.contains_key(&parent)
        )
    {
        return Err(invalid_command("prompt_revision.append"));
    }
    validate_revision_variables(&revision)?;

    let mut next = family.clone();
    next.revision_order.push(revision.revision_id);
    next.revisions.insert(revision.revision_id, revision);
    validate_prompt_family(&next)?;
    Ok(next)
}

/// Validates a fully resolved recipe against its immutable prompt revision.
///
/// # Errors
///
/// Returns a contract error for a missing revision, invalid revision number, unresolved or
/// mistyped variables, duplicate/missing inputs, or invalid render constraints.
pub fn validate_recipe(family: &PromptFamily, recipe: &Recipe) -> Result<(), ContractError> {
    validate_prompt_family(family)?;
    let revision = family
        .revisions
        .get(&recipe.prompt_revision_id)
        .ok_or_else(|| invalid_command("recipe.prompt_revision_id"))?;

    if recipe.revision == 0
        || recipe.constraints.duration.0 == 0
        || recipe.constraints.channels == 0
        || matches!(recipe.constraints.bpm_milli, Some(0))
    {
        return Err(invalid_command("recipe.constraints"));
    }

    let inputs = recipe
        .input_asset_ids
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    if inputs.len() != recipe.input_asset_ids.len()
        || (recipe.task == CapabilityId::LocalMockTransform && inputs.is_empty())
    {
        return Err(invalid_command("recipe.input_asset_ids"));
    }

    for name in recipe.resolved_variables.keys() {
        if !revision.variables.contains_key(name) {
            return Err(invalid_command("recipe.resolved_variables.unknown"));
        }
    }
    for (name, declaration) in &revision.variables {
        let resolved = recipe.resolved_variables.get(name);
        if (declaration.required || declaration.default_value.is_some()) && resolved.is_none() {
            return Err(invalid_command("recipe.resolved_variables.missing"));
        }
        if let Some(value) = resolved
            && (!value_matches_type(value, declaration.value_type)
                || (!declaration.allowed_values.is_empty()
                    && !declaration.allowed_values.contains(value)))
        {
            return Err(invalid_command("recipe.resolved_variables.value"));
        }
    }
    Ok(())
}

/// Returns a new recipe registry and rejects replacement of an immutable `(id, revision)` value.
///
/// # Errors
///
/// Returns a contract error when validation fails or the logical recipe ID already exists.
pub fn register_recipe(
    recipes: &BTreeMap<RecipeId, Recipe>,
    family: &PromptFamily,
    recipe: Recipe,
) -> Result<BTreeMap<RecipeId, Recipe>, ContractError> {
    validate_recipe(family, &recipe)?;
    if recipes.contains_key(&recipe.recipe_id) {
        return Err(invalid_command("recipe.immutable_id"));
    }
    let mut next = recipes.clone();
    next.insert(recipe.recipe_id, recipe);
    Ok(next)
}

fn validate_revision_variables(revision: &PromptRevision) -> Result<(), ContractError> {
    for (name, declaration) in &revision.variables {
        if name.as_str().is_empty() {
            return Err(invalid_schema("prompt_variable.name"));
        }
        if let Some(default) = &declaration.default_value
            && (!value_matches_type(default, declaration.value_type)
                || (!declaration.allowed_values.is_empty()
                    && !declaration.allowed_values.contains(default)))
        {
            return Err(invalid_schema("prompt_variable.default"));
        }

        let mut allowed = BTreeSet::new();
        for value in &declaration.allowed_values {
            if !value_matches_type(value, declaration.value_type) {
                return Err(invalid_schema("prompt_variable.allowed_values"));
            }
            let encoded = canonical_json(value)
                .map_err(|_| invalid_schema("prompt_variable.allowed_values"))?;
            if !allowed.insert(encoded) {
                return Err(invalid_schema("prompt_variable.allowed_values.duplicate"));
            }
        }
    }
    Ok(())
}

fn value_matches_type(value: &CanonicalValue, value_type: VariableType) -> bool {
    match (value_type, value) {
        (VariableType::Boolean, CanonicalValue::Boolean(_))
        | (VariableType::Integer, CanonicalValue::Integer(_))
        | (VariableType::Text, CanonicalValue::Text(_))
        | (VariableType::SampleDuration, CanonicalValue::Unsigned(_)) => true,
        (VariableType::AssetReference, CanonicalValue::Text(value)) => {
            value.as_str().parse::<AssetId>().is_ok()
        }
        _ => false,
    }
}

fn invalid_schema(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::InvalidSchema, path, false)
}

fn invalid_command(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::InvalidCommand, path, false)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use amp_types::{
        ActorId, CanonicalText, CanonicalValue, CapabilityId, PreservationLock, PromptFamily,
        PromptFamilyId, PromptRevision, PromptRevisionId, PromptVariable, ProviderSelector, Recipe,
        RecipeConstraints, RecipeId, RoutingProfile, SampleDuration, SampleRate, VariableType,
    };

    use super::{append_revision, register_recipe, validate_prompt_family, validate_recipe};

    fn id<T: std::str::FromStr>(suffix: u8) -> T
    where
        T::Err: std::fmt::Debug,
    {
        format!("00000000-0000-0000-0000-{suffix:012}")
            .parse()
            .expect("fixture ID should parse")
    }

    fn text(value: &str) -> CanonicalText {
        CanonicalText::new(value).expect("fixture text should be valid")
    }

    fn root_family() -> PromptFamily {
        let family_id = id::<PromptFamilyId>(1);
        let revision_id = id::<PromptRevisionId>(2);
        let revision = PromptRevision {
            revision_id,
            family_id,
            parent_revision_id: None,
            positive: text("Apply the deterministic local mock transform"),
            negative: text("Do not use a network"),
            structured: CanonicalValue::Object(BTreeMap::new()),
            variables: BTreeMap::from([(
                text("amount"),
                PromptVariable {
                    value_type: VariableType::Integer,
                    default_value: Some(CanonicalValue::Integer(1)),
                    allowed_values: vec![CanonicalValue::Integer(1), CanonicalValue::Integer(2)],
                    required: true,
                },
            )]),
            created_by: id::<ActorId>(3),
        };
        PromptFamily {
            family_id,
            name: text("Local mock"),
            revision_order: vec![revision_id],
            revisions: BTreeMap::from([(revision_id, revision)]),
        }
    }

    fn recipe(family: &PromptFamily) -> Recipe {
        Recipe {
            recipe_id: id::<RecipeId>(4),
            revision: 1,
            task: CapabilityId::LocalMockTransform,
            prompt_revision_id: family.revision_order[0],
            resolved_variables: BTreeMap::from([(text("amount"), CanonicalValue::Integer(1))]),
            input_asset_ids: vec![id(5)],
            selector: ProviderSelector::Automatic {
                profile: RoutingProfile::Private,
            },
            constraints: RecipeConstraints {
                bpm_milli: Some(120_000),
                key: Some(text("C major")),
                duration: SampleDuration(480),
                sample_rate: SampleRate::new(48_000).expect("sample rate"),
                channels: 1,
                preservation_locks: BTreeSet::from([PreservationLock::Timing]),
                target_traits: BTreeSet::new(),
            },
            seed: 7,
            policy_ref: text("r0-local-private"),
            evaluation_profile: text("mock-conformance"),
            created_by: id::<ActorId>(3),
        }
    }

    #[test]
    fn appends_without_mutating_the_prior_family() {
        let family = root_family();
        let child_id = id::<PromptRevisionId>(6);
        let child = PromptRevision {
            revision_id: child_id,
            family_id: family.family_id,
            parent_revision_id: Some(family.revision_order[0]),
            positive: text("Second immutable revision"),
            negative: text("No network"),
            structured: CanonicalValue::Null,
            variables: BTreeMap::new(),
            created_by: id::<ActorId>(3),
        };
        let next = append_revision(&family, child).expect("child should append");
        assert_eq!(family.revisions.len(), 1);
        assert_eq!(next.revisions.len(), 2);
        assert_eq!(next.revision_order.last(), Some(&child_id));
    }

    #[test]
    fn rejects_invalid_revision_graph_and_variable_values() {
        let mut family = root_family();
        family.revision_order.push(family.revision_order[0]);
        assert!(validate_prompt_family(&family).is_err());

        let family = root_family();
        let mut invalid = recipe(&family);
        invalid
            .resolved_variables
            .insert(text("amount"), CanonicalValue::Text(text("loud")));
        assert!(validate_recipe(&family, &invalid).is_err());
    }

    #[test]
    fn recipe_ids_are_immutable() {
        let family = root_family();
        let recipe = recipe(&family);
        let recipes = register_recipe(&BTreeMap::new(), &family, recipe.clone())
            .expect("first recipe should register");
        assert!(register_recipe(&recipes, &family, recipe).is_err());
    }
}
