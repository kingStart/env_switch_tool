use std::collections::{HashMap, HashSet};

use crate::model::env_variable::PathMode;
use crate::model::managed_group::ManagedGroup;

/// How a key's value is composed from prepend/append segments plus an optional
/// pre-existing value. Shell writers use this to emit native list operations
/// instead of string interpolation (which breaks for e.g. fish's PATH list).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ValueComposition {
    pub prepends: Vec<String>,
    pub appends: Vec<String>,
    /// True when the value is built on top of the variable's current value.
    pub uses_existing: bool,
}

/// Resolved environment: the final set of key-value pairs after merging all active groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedEnvironment {
    pub variables: HashMap<String, String>,
    /// Keys managed by envshelf (for cleanup/unset tracking).
    pub managed_keys: Vec<String>,
    /// Per-key composition info for keys built with prepend/append.
    pub compositions: HashMap<String, ValueComposition>,
}

/// Domain Service: resolves conflicts across multiple active groups
/// and computes the final merged environment snapshot.
pub struct GroupPolicy;

impl GroupPolicy {
    /// Merge all active groups into a single resolved environment.
    /// Conflict resolution: higher priority wins.
    /// PATH-like variables are merged with prepend/append semantics.
    pub fn resolve(groups: &[&ManagedGroup], path_separator: &str) -> ResolvedEnvironment {
        let mut sorted: Vec<&&ManagedGroup> = groups.iter().collect();
        // Sort by priority ascending so higher priority overwrites later
        sorted.sort_by_key(|g| g.priority());

        let mut result: HashMap<String, String> = HashMap::new();
        let mut prepends: HashMap<String, Vec<String>> = HashMap::new();
        let mut appends: HashMap<String, Vec<String>> = HashMap::new();
        // Keys that also have an explicit Override value: their prepend/append
        // builds on that value, not on the variable's current value.
        let mut overridden: HashSet<String> = HashSet::new();

        for group in &sorted {
            for var in group.variables() {
                match var.path_mode() {
                    PathMode::Override => {
                        overridden.insert(var.key().to_string());
                        result.insert(var.key().to_string(), var.value().to_string());
                    }
                    PathMode::Prepend => {
                        prepends
                            .entry(var.key().to_string())
                            .or_default()
                            .push(var.value().to_string());
                    }
                    PathMode::Append => {
                        appends
                            .entry(var.key().to_string())
                            .or_default()
                            .push(var.value().to_string());
                    }
                }
            }
        }

        // Merge prepend/append into result
        for (key, parts) in &prepends {
            let prepend_str = parts.join(path_separator);
            let existing = result
                .get(key)
                .cloned()
                .unwrap_or_else(|| format!("${{{key}}}"));
            result.insert(
                key.clone(),
                format!("{prepend_str}{path_separator}{existing}"),
            );
        }
        for (key, parts) in &appends {
            let append_str = parts.join(path_separator);
            let existing = result
                .get(key)
                .cloned()
                .unwrap_or_else(|| format!("${{{key}}}"));
            result.insert(
                key.clone(),
                format!("{existing}{path_separator}{append_str}"),
            );
        }

        let managed_keys: Vec<String> = result.keys().cloned().collect();

        // Record how each key was composed so writers can emit native operations.
        let mut compositions: HashMap<String, ValueComposition> = HashMap::new();
        let mut touched: Vec<&String> = prepends.keys().chain(appends.keys()).collect();
        touched.sort();
        touched.dedup();
        for key in touched {
            compositions.insert(
                key.clone(),
                ValueComposition {
                    prepends: prepends.get(key).cloned().unwrap_or_default(),
                    appends: appends.get(key).cloned().unwrap_or_default(),
                    uses_existing: !overridden.contains(key.as_str()),
                },
            );
        }

        ResolvedEnvironment {
            variables: result,
            managed_keys,
            compositions,
        }
    }

    /// Determine which keys need to be unset when transitioning from old to new resolved state.
    pub fn diff_unset_keys(old: &ResolvedEnvironment, new: &ResolvedEnvironment) -> Vec<String> {
        old.managed_keys
            .iter()
            .filter(|k| !new.variables.contains_key(*k))
            .cloned()
            .collect()
    }
}
