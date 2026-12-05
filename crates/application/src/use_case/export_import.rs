use envshelf_domain::error::DomainError;
use envshelf_domain::model::env_variable::{EnvVariable, PathMode};
use envshelf_domain::model::group_kind::GroupKind;
use envshelf_domain::model::hosts_entry::HostsEntry;
use envshelf_domain::model::managed_group::ManagedGroup;
use envshelf_domain::model::priority::Priority;
use envshelf_domain::repository::GroupRepository;

/// Current file format version written by `export`.
pub const EXPORT_VERSION: u32 = 2;

/// Portable exchange format for import/export (JSON-based).
///
/// Version history:
/// - `1`: initial format.
/// - `2`: identical shape; `version` is now validated and unknown future
///   versions are rejected instead of silently half-imported.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExportData {
    pub version: u32,
    pub groups: Vec<ExportGroup>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExportGroup {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub priority: u32,
    #[serde(default)]
    pub variables: Vec<ExportVariable>,
    #[serde(default)]
    pub hosts_entries: Vec<ExportHostsEntry>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExportVariable {
    pub key: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub path_mode: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExportHostsEntry {
    pub ip: String,
    pub hostname: String,
}

/// How to resolve a name collision during import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImportMode {
    /// Keep the local environment, skip the incoming one.
    #[default]
    Skip,
    /// Replace the local environment with the incoming one.
    Overwrite,
    /// Import under a free name (`<name>-imported`, `-imported-2`, ...).
    Rename,
}

impl ImportMode {
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "skip" | "merge" => Ok(ImportMode::Skip),
            "overwrite" | "replace" => Ok(ImportMode::Overwrite),
            "rename" | "copy" => Ok(ImportMode::Rename),
            other => Err(DomainError::InvalidImportOption(format!(
                "unknown import mode '{other}' (expected skip|overwrite|rename)"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ImportMode::Skip => "skip",
            ImportMode::Overwrite => "overwrite",
            ImportMode::Rename => "rename",
        }
    }
}

/// Per-run import settings.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    pub mode: ImportMode,
    /// When `Some`, only environments whose name is listed are migrated.
    pub groups: Option<Vec<String>>,
}

/// Preview of what a file contains, used by `--dry-run` and the GUI dialog so
/// the migration can be scoped per environment before anything is written.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportPreview {
    pub version: u32,
    pub groups: Vec<PreviewGroup>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PreviewGroup {
    pub name: String,
    pub description: String,
    pub variable_count: usize,
    pub hosts_count: usize,
    /// Whether an environment with the same name already exists locally.
    pub exists: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RenamedGroup {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FailedGroup {
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ImportResult {
    pub imported: u32,
    pub skipped: u32,
    pub overwritten: u32,
    pub renamed: Vec<RenamedGroup>,
    pub failed: Vec<FailedGroup>,
}

pub struct ExportImportUseCase<'a> {
    repo: &'a dyn GroupRepository,
}

impl<'a> ExportImportUseCase<'a> {
    pub fn new(repo: &'a dyn GroupRepository) -> Self {
        Self { repo }
    }

    /// Export all groups (or specific ones) to portable JSON format.
    pub fn export(&self, filter: Option<&[String]>) -> Result<ExportData, DomainError> {
        let all_groups = self.repo.find_all()?;
        let groups: Vec<ManagedGroup> = match filter {
            Some(names) => all_groups
                .into_iter()
                .filter(|g| names.iter().any(|n| n == g.name()))
                .collect(),
            None => all_groups,
        };

        let export_groups = groups
            .iter()
            .map(|g| ExportGroup {
                name: g.name().to_string(),
                description: g.description().to_string(),
                kind: g.kind().to_string(),
                active: g.is_active(),
                priority: g.priority().value(),
                variables: g
                    .variables()
                    .iter()
                    .map(|v| ExportVariable {
                        key: v.key().to_string(),
                        value: v.value().to_string(),
                        path_mode: match v.path_mode() {
                            PathMode::Override => "override".to_string(),
                            PathMode::Prepend => "prepend".to_string(),
                            PathMode::Append => "append".to_string(),
                        },
                    })
                    .collect(),
                hosts_entries: g
                    .hosts_entries()
                    .iter()
                    .map(|e| ExportHostsEntry {
                        ip: e.ip().to_string(),
                        hostname: e.hostname().to_string(),
                    })
                    .collect(),
            })
            .collect();

        Ok(ExportData {
            version: EXPORT_VERSION,
            groups: export_groups,
        })
    }

    /// List the environments contained in an import file without writing anything.
    pub fn preview(&self, data: &ExportData) -> Result<ImportPreview, DomainError> {
        Self::ensure_supported(data.version)?;
        let mut groups = Vec::with_capacity(data.groups.len());
        for eg in &data.groups {
            groups.push(PreviewGroup {
                name: eg.name.clone(),
                description: eg.description.clone(),
                variable_count: eg.variables.len(),
                hosts_count: eg.hosts_entries.len(),
                exists: self.repo.exists(&eg.name)?,
            });
        }
        Ok(ImportPreview {
            version: data.version,
            groups,
        })
    }

    /// Import environments from JSON data, migrating only the selected names.
    pub fn import(
        &self,
        data: &ExportData,
        options: &ImportOptions,
    ) -> Result<ImportResult, DomainError> {
        Self::ensure_supported(data.version)?;

        let mut result = ImportResult::default();

        for eg in &data.groups {
            // Per-environment migration: names not selected are left untouched.
            if let Some(selected) = &options.groups {
                if !selected.iter().any(|n| n == &eg.name) {
                    result.skipped += 1;
                    continue;
                }
            }

            let (variables, invalid) = Self::parse_variables(eg);
            if let Some(reason) = invalid {
                result.failed.push(FailedGroup {
                    name: eg.name.clone(),
                    reason,
                });
                continue;
            }

            let hosts_entries: Vec<HostsEntry> = eg
                .hosts_entries
                .iter()
                .filter_map(|e| HostsEntry::new(&e.ip, &e.hostname).ok())
                .collect();

            let exists = self.repo.exists(&eg.name)?;
            let (target_name, renamed) = match (exists, options.mode) {
                (false, _) => (eg.name.clone(), false),
                (true, ImportMode::Skip) => {
                    result.skipped += 1;
                    continue;
                }
                (true, ImportMode::Overwrite) => (eg.name.clone(), false),
                (true, ImportMode::Rename) => (self.free_name(&eg.name)?, true),
            };

            let group = ManagedGroup::from_state(
                target_name.clone(),
                eg.description.clone(),
                GroupKind::parse(&eg.kind),
                variables,
                hosts_entries,
                eg.active,
                Priority::new(eg.priority),
            );
            self.repo.save(&group)?;

            if renamed {
                result.renamed.push(RenamedGroup {
                    from: eg.name.clone(),
                    to: target_name,
                });
            } else if exists {
                result.overwritten += 1;
            } else {
                result.imported += 1;
            }
        }

        Ok(result)
    }

    fn ensure_supported(version: u32) -> Result<(), DomainError> {
        if version == 0 || version > EXPORT_VERSION {
            return Err(DomainError::InvalidImportOption(format!(
                "unsupported config version {version} (supported: 1..={EXPORT_VERSION})"
            )));
        }
        Ok(())
    }

    /// Parse variables, returning the valid ones plus the first error, if any.
    ///
    /// Invalid entries are reported instead of being silently dropped: an import
    /// that loses a variable without saying so is worse than a failed import.
    fn parse_variables(eg: &ExportGroup) -> (Vec<EnvVariable>, Option<String>) {
        let mut variables = Vec::with_capacity(eg.variables.len());
        for v in &eg.variables {
            let mode = match v.path_mode.as_str() {
                "prepend" => PathMode::Prepend,
                "append" => PathMode::Append,
                _ => PathMode::Override,
            };
            match EnvVariable::with_path_mode(&v.key, &v.value, mode) {
                Ok(var) => variables.push(var),
                Err(e) => return (Vec::new(), Some(format!("variable '{}': {e}", v.key))),
            }
        }
        (variables, None)
    }

    /// `<name>-imported`, then `-imported-2`, `-imported-3`, ...
    fn free_name(&self, name: &str) -> Result<String, DomainError> {
        let base = format!("{name}-imported");
        if !self.repo.exists(&base)? {
            return Ok(base);
        }
        for n in 2..10_000u32 {
            let candidate = format!("{base}-{n}");
            if !self.repo.exists(&candidate)? {
                return Ok(candidate);
            }
        }
        Err(DomainError::GroupAlreadyExists(base))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::CreateGroupRequest;
    use crate::use_case::manage_group::ManageGroupUseCase;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemoryRepo {
        groups: Mutex<Vec<ManagedGroup>>,
    }

    impl GroupRepository for MemoryRepo {
        fn find_by_name(&self, name: &str) -> Result<Option<ManagedGroup>, DomainError> {
            Ok(self
                .groups
                .lock()
                .unwrap()
                .iter()
                .find(|g| g.name() == name)
                .cloned())
        }
        fn find_all(&self) -> Result<Vec<ManagedGroup>, DomainError> {
            Ok(self.groups.lock().unwrap().clone())
        }
        fn find_active(&self) -> Result<Vec<ManagedGroup>, DomainError> {
            Ok(self
                .groups
                .lock()
                .unwrap()
                .iter()
                .filter(|g| g.is_active())
                .cloned()
                .collect())
        }
        fn save(&self, group: &ManagedGroup) -> Result<(), DomainError> {
            let mut groups = self.groups.lock().unwrap();
            if let Some(pos) = groups.iter().position(|g| g.name() == group.name()) {
                groups[pos] = group.clone();
            } else {
                groups.push(group.clone());
            }
            Ok(())
        }
        fn delete(&self, name: &str) -> Result<(), DomainError> {
            self.groups.lock().unwrap().retain(|g| g.name() != name);
            Ok(())
        }
        fn exists(&self, name: &str) -> Result<bool, DomainError> {
            Ok(self.groups.lock().unwrap().iter().any(|g| g.name() == name))
        }
    }

    fn seed(repo: &MemoryRepo, name: &str, value: &str) {
        let uc = ManageGroupUseCase::new(repo);
        uc.create_group(CreateGroupRequest {
            name: name.to_string(),
            description: String::new(),
            kind: GroupKind::parse("env"),
            priority: 0,
        })
        .unwrap();
        uc.add_variable(crate::dto::AddVariableRequest {
            group_name: name.to_string(),
            key: "API_URL".to_string(),
            value: value.to_string(),
            path_mode: PathMode::Override,
        })
        .unwrap();
    }

    fn data_with(names: &[&str]) -> ExportData {
        ExportData {
            version: EXPORT_VERSION,
            groups: names
                .iter()
                .map(|n| ExportGroup {
                    name: (*n).to_string(),
                    description: String::new(),
                    kind: "env".to_string(),
                    active: false,
                    priority: 0,
                    variables: vec![ExportVariable {
                        key: "API_URL".to_string(),
                        value: format!("http://{n}.local"),
                        path_mode: "override".to_string(),
                    }],
                    hosts_entries: Vec::new(),
                })
                .collect(),
        }
    }

    #[test]
    fn import_skip_keeps_existing_group() {
        let repo = MemoryRepo::default();
        seed(&repo, "local", "http://old");
        let uc = ExportImportUseCase::new(&repo);

        let result = uc
            .import(
                &data_with(&["local"]),
                &ImportOptions {
                    mode: ImportMode::Skip,
                    groups: None,
                },
            )
            .unwrap();

        assert_eq!(result.skipped, 1);
        assert_eq!(result.imported, 0);
        let group = repo.find_by_name("local").unwrap().unwrap();
        assert_eq!(group.variables()[0].value(), "http://old");
    }

    #[test]
    fn import_overwrite_replaces_group() {
        let repo = MemoryRepo::default();
        seed(&repo, "local", "http://old");
        let uc = ExportImportUseCase::new(&repo);

        let result = uc
            .import(
                &data_with(&["local"]),
                &ImportOptions {
                    mode: ImportMode::Overwrite,
                    groups: None,
                },
            )
            .unwrap();

        assert_eq!(result.overwritten, 1);
        let group = repo.find_by_name("local").unwrap().unwrap();
        assert_eq!(group.variables()[0].value(), "http://local.local");
    }

    #[test]
    fn import_rename_creates_unique_name() {
        let repo = MemoryRepo::default();
        seed(&repo, "local", "http://old");
        let uc = ExportImportUseCase::new(&repo);

        let result = uc
            .import(
                &data_with(&["local"]),
                &ImportOptions {
                    mode: ImportMode::Rename,
                    groups: None,
                },
            )
            .unwrap();

        assert_eq!(result.renamed.len(), 1);
        assert_eq!(result.renamed[0].to, "local-imported");
        assert!(repo.exists("local-imported").unwrap());
        // Original stays untouched.
        assert_eq!(
            repo.find_by_name("local").unwrap().unwrap().variables()[0].value(),
            "http://old"
        );
    }

    #[test]
    fn import_only_selected_environments() {
        let repo = MemoryRepo::default();
        let uc = ExportImportUseCase::new(&repo);

        let result = uc
            .import(
                &data_with(&["a", "b", "c"]),
                &ImportOptions {
                    mode: ImportMode::Skip,
                    groups: Some(vec!["b".to_string()]),
                },
            )
            .unwrap();

        assert_eq!(result.imported, 1);
        assert_eq!(result.skipped, 2);
        assert!(repo.exists("b").unwrap());
        assert!(!repo.exists("a").unwrap());
        assert!(!repo.exists("c").unwrap());
    }

    #[test]
    fn preview_reports_existing_groups() {
        let repo = MemoryRepo::default();
        seed(&repo, "local", "http://old");
        let uc = ExportImportUseCase::new(&repo);

        let preview = uc.preview(&data_with(&["local", "remote"])).unwrap();
        assert_eq!(preview.version, EXPORT_VERSION);
        assert_eq!(preview.groups.len(), 2);
        assert!(preview.groups[0].exists);
        assert!(!preview.groups[1].exists);
    }

    #[test]
    fn import_rejects_unknown_version() {
        let repo = MemoryRepo::default();
        let uc = ExportImportUseCase::new(&repo);
        let mut data = data_with(&["a"]);
        data.version = EXPORT_VERSION + 1;

        let err = uc
            .import(
                &data,
                &ImportOptions {
                    mode: ImportMode::Skip,
                    groups: None,
                },
            )
            .unwrap_err();
        assert!(matches!(err, DomainError::InvalidImportOption(_)));
    }

    #[test]
    fn invalid_variable_fails_group_instead_of_dropping_it() {
        let repo = MemoryRepo::default();
        let uc = ExportImportUseCase::new(&repo);
        let mut data = data_with(&["a"]);
        data.groups[0].variables[0].key = "BAD KEY".to_string();

        let result = uc
            .import(
                &data,
                &ImportOptions {
                    mode: ImportMode::Skip,
                    groups: None,
                },
            )
            .unwrap();

        assert_eq!(result.failed.len(), 1);
        assert_eq!(result.imported, 0);
        assert!(!repo.exists("a").unwrap());
    }

    #[test]
    fn import_mode_parses_aliases() {
        assert_eq!(ImportMode::parse("merge").unwrap(), ImportMode::Skip);
        assert_eq!(ImportMode::parse("REPLACE").unwrap(), ImportMode::Overwrite);
        assert_eq!(ImportMode::parse("copy").unwrap(), ImportMode::Rename);
        assert!(ImportMode::parse("bogus").is_err());
    }

    #[test]
    fn export_roundtrips_through_import() {
        let repo = MemoryRepo::default();
        seed(&repo, "local", "http://old");
        let uc = ExportImportUseCase::new(&repo);

        let exported = uc.export(None).unwrap();
        assert_eq!(exported.version, EXPORT_VERSION);
        let json = serde_json::to_string(&exported).unwrap();
        let parsed: ExportData = serde_json::from_str(&json).unwrap();

        let other = MemoryRepo::default();
        let uc2 = ExportImportUseCase::new(&other);
        let result = uc2
            .import(
                &parsed,
                &ImportOptions {
                    mode: ImportMode::Skip,
                    groups: None,
                },
            )
            .unwrap();
        assert_eq!(result.imported, 1);
        assert_eq!(
            other.find_by_name("local").unwrap().unwrap().variables()[0].value(),
            "http://old"
        );
    }
}
