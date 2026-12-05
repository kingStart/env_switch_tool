use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use envshelf_domain::error::DomainError;
use envshelf_domain::model::env_variable::{EnvVariable, PathMode};
use envshelf_domain::model::group_kind::GroupKind;
use envshelf_domain::model::hosts_entry::HostsEntry;
use envshelf_domain::model::managed_group::ManagedGroup;
use envshelf_domain::model::priority::Priority;
use envshelf_domain::repository::GroupRepository;

#[derive(Debug, Serialize, Deserialize)]
struct ConfigFile {
    #[serde(default)]
    groups: Vec<GroupEntry>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct GroupEntry {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    priority: u32,
    #[serde(default)]
    variables: Vec<VariableEntry>,
    #[serde(default)]
    hosts_entries: Vec<HostsEntryEntry>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct VariableEntry {
    key: String,
    value: String,
    #[serde(default = "default_path_mode")]
    path_mode: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct HostsEntryEntry {
    ip: String,
    hostname: String,
}

fn default_kind() -> String {
    "env".to_string()
}

fn default_path_mode() -> String {
    "override".to_string()
}

impl GroupEntry {
    fn to_domain(&self) -> ManagedGroup {
        // `kind` is legacy metadata only: an environment may hold both variables
        // and hosts entries, so the stored kind must not gate content.
        let kind = GroupKind::parse(&self.kind);

        let variables: Vec<EnvVariable> = self
            .variables
            .iter()
            .filter_map(|v| {
                let mode = match v.path_mode.as_str() {
                    "prepend" => PathMode::Prepend,
                    "append" => PathMode::Append,
                    _ => PathMode::Override,
                };
                EnvVariable::with_path_mode(&v.key, &v.value, mode).ok()
            })
            .collect();

        let hosts_entries: Vec<HostsEntry> = self
            .hosts_entries
            .iter()
            .filter_map(|e| HostsEntry::new(&e.ip, &e.hostname).ok())
            .collect();

        ManagedGroup::from_state(
            self.name.clone(),
            self.description.clone(),
            kind,
            variables,
            hosts_entries,
            self.active,
            Priority::new(self.priority),
        )
    }

    fn from_domain(group: &ManagedGroup) -> Self {
        Self {
            name: group.name().to_string(),
            description: group.description().to_string(),
            kind: group.kind().to_string(),
            active: group.is_active(),
            priority: group.priority().value(),
            variables: group
                .variables()
                .iter()
                .map(|v| VariableEntry {
                    key: v.key().to_string(),
                    value: v.value().to_string(),
                    path_mode: match v.path_mode() {
                        PathMode::Override => "override".to_string(),
                        PathMode::Prepend => "prepend".to_string(),
                        PathMode::Append => "append".to_string(),
                    },
                })
                .collect(),
            hosts_entries: group
                .hosts_entries()
                .iter()
                .map(|e| HostsEntryEntry {
                    ip: e.ip().to_string(),
                    hostname: e.hostname().to_string(),
                })
                .collect(),
        }
    }
}

pub struct TomlGroupRepository {
    config_path: PathBuf,
}

impl TomlGroupRepository {
    pub fn new(config_path: impl Into<PathBuf>) -> Self {
        Self {
            config_path: config_path.into(),
        }
    }

    pub fn ensure_config_dir(&self) -> Result<(), DomainError> {
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                DomainError::GroupNotFound(format!("failed to create config dir: {e}"))
            })?;
        }
        Ok(())
    }

    fn load(&self) -> Result<ConfigFile, DomainError> {
        if !self.config_path.exists() {
            return Ok(ConfigFile { groups: Vec::new() });
        }
        let content = fs::read_to_string(&self.config_path)
            .map_err(|e| DomainError::GroupNotFound(format!("failed to read config: {e}")))?;
        toml::from_str(&content)
            .map_err(|e| DomainError::GroupNotFound(format!("failed to parse config: {e}")))
    }

    fn persist(&self, config: &ConfigFile) -> Result<(), DomainError> {
        self.ensure_config_dir()?;
        let content = toml::to_string_pretty(config)
            .map_err(|e| DomainError::GroupNotFound(format!("failed to serialize config: {e}")))?;
        fs::write(&self.config_path, content)
            .map_err(|e| DomainError::GroupNotFound(format!("failed to write config: {e}")))
    }
}

impl GroupRepository for TomlGroupRepository {
    fn find_by_name(&self, name: &str) -> Result<Option<ManagedGroup>, DomainError> {
        let config = self.load()?;
        Ok(config
            .groups
            .iter()
            .find(|g| g.name == name)
            .map(|g| g.to_domain()))
    }

    fn find_all(&self) -> Result<Vec<ManagedGroup>, DomainError> {
        let config = self.load()?;
        Ok(config.groups.iter().map(|g| g.to_domain()).collect())
    }

    fn find_active(&self) -> Result<Vec<ManagedGroup>, DomainError> {
        let config = self.load()?;
        Ok(config
            .groups
            .iter()
            .filter(|g| g.active)
            .map(|g| g.to_domain())
            .collect())
    }

    fn save(&self, group: &ManagedGroup) -> Result<(), DomainError> {
        let mut config = self.load()?;
        let entry = GroupEntry::from_domain(group);

        if let Some(pos) = config.groups.iter().position(|g| g.name == group.name()) {
            config.groups[pos] = entry;
        } else {
            config.groups.push(entry);
        }

        self.persist(&config)
    }

    fn delete(&self, name: &str) -> Result<(), DomainError> {
        let mut config = self.load()?;
        config.groups.retain(|g| g.name != name);
        self.persist(&config)
    }

    fn exists(&self, name: &str) -> Result<bool, DomainError> {
        let config = self.load()?;
        Ok(config.groups.iter().any(|g| g.name == name))
    }
}
