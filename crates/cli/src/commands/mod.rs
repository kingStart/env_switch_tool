use std::fs;
use std::path::Path;

use envshelf_application::dto::{
    AddHostsEntryRequest, AddVariableRequest, CreateGroupRequest, DuplicateGroupRequest,
};
use envshelf_application::port::StateFileWriter;
use envshelf_application::use_case::disable_group::DisableGroupUseCase;
use envshelf_application::use_case::enable_group::EnableGroupUseCase;
use envshelf_application::use_case::export_import::{
    ExportData, ExportImportUseCase, ImportMode, ImportOptions,
};
use envshelf_application::use_case::manage_group::ManageGroupUseCase;
use envshelf_application::use_case::sync_environment::SyncEnvironmentUseCase;
use envshelf_domain::error::DomainError;
use envshelf_domain::model::env_variable::PathMode;
use envshelf_domain::model::group_kind::GroupKind;
use envshelf_domain::repository::GroupRepository;
use envshelf_domain::service::group_policy::GroupPolicy;
use envshelf_infrastructure::TomlGroupRepository;

pub fn init(config_dir: &Path, repo: &TomlGroupRepository) -> Result<(), DomainError> {
    repo.ensure_config_dir()?;
    println!("Initialized envshelf at: {}", config_dir.display());

    if std::env::var("ENVSHELF_SKIP_INJECT").is_ok() {
        return Ok(());
    }

    let injected = auto_inject_hooks(config_dir);
    if injected.is_empty() {
        println!();
        println!("Could not auto-detect shell profiles. Add manually:");
        println!("  bash/zsh: eval \"$(envshelf shell init bash)\"");
        println!("  fish:     envshelf shell init fish | source");
        println!("  pwsh:     envshelf shell init pwsh | Invoke-Expression");
    } else {
        println!();
        println!("Shell hooks auto-installed to:");
        for path in &injected {
            println!("  {}", path.display());
        }
        println!();
        println!("Restart your shell or run `source <profile>` to activate.");
    }
    Ok(())
}

const HOOK_MARKER: &str = "# >>> envshelf hook >>>";
const HOOK_MARKER_END: &str = "# <<< envshelf hook <<<";

fn auto_inject_hooks(_config_dir: &Path) -> Vec<std::path::PathBuf> {
    let mut injected = Vec::new();
    let home = dirs::home_dir().unwrap_or_default();

    let bashrc = home.join(".bashrc");
    if bashrc.exists() && inject_hook_to_file(&bashrc, "bash").is_ok() {
        injected.push(bashrc);
    }

    let zshrc = home.join(".zshrc");
    if zshrc.exists() && inject_hook_to_file(&zshrc, "zsh").is_ok() {
        injected.push(zshrc);
    }

    let fish_config = home.join(".config").join("fish").join("config.fish");
    let fish_dir_exists = fish_config.parent().map(|p| p.exists()).unwrap_or(false);
    if (fish_config.exists() || fish_dir_exists)
        && inject_hook_to_file(&fish_config, "fish").is_ok()
    {
        injected.push(fish_config);
    }

    for ps_profile in get_powershell_profiles() {
        if inject_hook_to_file(&ps_profile, "pwsh").is_ok() {
            injected.push(ps_profile);
        }
    }

    injected
}

fn inject_hook_to_file(profile_path: &Path, shell_type: &str) -> Result<(), std::io::Error> {
    let existing = if profile_path.exists() {
        fs::read_to_string(profile_path)?
    } else {
        String::new()
    };

    // Strip any legacy envtools hook block so the new envshelf hook takes over.
    let existing = strip_legacy_hook_block(&existing);

    // Already injected
    if existing.contains(HOOK_MARKER) {
        return Ok(());
    }

    let config_dir = super::default_config_dir();

    let hook_body = match shell_type {
        "pwsh" => generate_powershell_hook(&config_dir),
        "fish" => "envshelf shell init fish | source".to_string(),
        _ => format!("eval \"$(envshelf shell init {shell_type})\""),
    };

    let block = format!("\n{HOOK_MARKER}\n{hook_body}\n{HOOK_MARKER_END}\n");

    if let Some(parent) = profile_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut content = existing;
    content.push_str(&block);
    fs::write(profile_path, content)
}

/// Remove any block delimited by the legacy envtools hook markers.
fn strip_legacy_hook_block(content: &str) -> String {
    let mut out = Vec::new();
    let mut in_block = false;
    for line in content.lines() {
        let t = line.trim();
        if t.contains(">>> envtools hook >>>") {
            in_block = true;
            continue;
        }
        if t.contains("<<< envtools hook <<<") {
            in_block = false;
            continue;
        }
        if !in_block {
            out.push(line);
        }
    }
    let mut s = out.join("\n");
    if !s.is_empty() {
        s.push('\n');
    }
    s
}

fn get_powershell_profiles() -> Vec<std::path::PathBuf> {
    let mut profiles = Vec::new();
    if cfg!(windows) {
        if let Some(home) = dirs::home_dir() {
            let docs = home.join("Documents");
            // PowerShell Core (7+)
            let ps_core = docs
                .join("PowerShell")
                .join("Microsoft.PowerShell_profile.ps1");
            if fs::create_dir_all(ps_core.parent().unwrap()).is_ok() {
                profiles.push(ps_core);
            }
            // Windows PowerShell (5.x)
            let ps_legacy = docs
                .join("WindowsPowerShell")
                .join("Microsoft.PowerShell_profile.ps1");
            if fs::create_dir_all(ps_legacy.parent().unwrap()).is_ok() {
                profiles.push(ps_legacy);
            }
        }
    } else if let Some(home) = dirs::home_dir() {
        let ps_unix = home
            .join(".config")
            .join("powershell")
            .join("Microsoft.PowerShell_profile.ps1");
        if ps_unix.parent().map(|p| p.exists()).unwrap_or(false) {
            profiles.push(ps_unix);
        }
    }
    profiles
}

pub fn group_list(repo: &dyn GroupRepository) -> Result<(), DomainError> {
    let uc = ManageGroupUseCase::new(repo);
    let groups = uc.list_groups()?;

    if groups.is_empty() {
        println!("No groups defined. Create one with: envshelf group create <name>");
        return Ok(());
    }

    println!(
        "{:<20} {:<8} {:<8} {:<6} HOSTS",
        "NAME", "ACTIVE", "PRIO", "VARS"
    );
    println!("{}", "-".repeat(70));
    for g in &groups {
        let status = if g.active { "[ON]" } else { "[OFF]" };
        println!(
            "{:<20} {:<8} {:<8} {:<6} {}",
            g.name, status, g.priority, g.variable_count, g.hosts_count
        );
    }
    Ok(())
}

pub fn group_create(
    repo: &dyn GroupRepository,
    name: &str,
    description: &str,
    kind_str: &str,
    priority: u32,
) -> Result<(), DomainError> {
    // `kind` is kept for backward compatibility but no longer restricts what an
    // environment can hold: variables and hosts entries may coexist.
    let kind = GroupKind::parse(kind_str);
    let uc = ManageGroupUseCase::new(repo);
    uc.create_group(CreateGroupRequest {
        name: name.to_string(),
        description: description.to_string(),
        kind,
        priority,
    })?;
    println!("Created group: {name}");
    Ok(())
}

pub fn group_delete(repo: &dyn GroupRepository, name: &str) -> Result<(), DomainError> {
    let uc = ManageGroupUseCase::new(repo);
    uc.delete_group(name)?;
    println!("Deleted group: {name}");
    Ok(())
}

pub fn group_duplicate(
    repo: &dyn GroupRepository,
    source: &str,
    target: &str,
) -> Result<(), DomainError> {
    let uc = ManageGroupUseCase::new(repo);
    uc.duplicate_group(DuplicateGroupRequest {
        source_name: source.to_string(),
        target_name: target.to_string(),
    })?;
    println!("Duplicated group '{source}' -> '{target}'");
    Ok(())
}

pub fn group_show(repo: &dyn GroupRepository, name: &str) -> Result<(), DomainError> {
    let uc = ManageGroupUseCase::new(repo);
    let detail = uc.show_group(name)?;

    println!("Group: {}", detail.name);
    println!("Description: {}", detail.description);
    println!("Active: {}", detail.active);
    println!("Priority: {}", detail.priority);

    println!("Variables:");
    if detail.variables.is_empty() {
        println!("  (none)");
    } else {
        for v in &detail.variables {
            let mode_tag = match v.path_mode {
                PathMode::Override => "",
                PathMode::Prepend => " [prepend]",
                PathMode::Append => " [append]",
            };
            println!("  {} = {}{}", v.key, v.value, mode_tag);
        }
    }

    println!("Hosts entries:");
    if detail.hosts_entries.is_empty() {
        println!("  (none)");
    } else {
        for e in &detail.hosts_entries {
            println!("  {} {}", e.ip, e.hostname);
        }
    }
    Ok(())
}

pub fn set_vars(
    repo: &dyn GroupRepository,
    writer: &dyn StateFileWriter,
    group: &str,
    vars: &[String],
) -> Result<(), DomainError> {
    let uc = ManageGroupUseCase::new(repo);
    for var_str in vars {
        let (key, value, mode) = parse_var_assignment(var_str)?;
        uc.add_variable(AddVariableRequest {
            group_name: group.to_string(),
            key,
            value,
            path_mode: mode,
        })?;
    }
    println!("Updated {} variable(s) in group '{group}'", vars.len());
    resync_if_active(repo, writer)
}

pub fn unset_vars(
    repo: &dyn GroupRepository,
    writer: &dyn StateFileWriter,
    group: &str,
    keys: &[String],
) -> Result<(), DomainError> {
    let uc = ManageGroupUseCase::new(repo);
    for key in keys {
        uc.remove_variable(group, key)?;
    }
    println!("Removed {} variable(s) from group '{group}'", keys.len());
    resync_if_active(repo, writer)
}

/// Rewrite the state files after a content change so already-open shells pick the
/// change up on their next prompt. Only needed when something is actually active.
fn resync_if_active(
    repo: &dyn GroupRepository,
    writer: &dyn StateFileWriter,
) -> Result<(), DomainError> {
    if repo.find_active()?.is_empty() {
        return Ok(());
    }
    SyncEnvironmentUseCase::new(repo, writer).execute()
}

pub fn enable(
    repo: &dyn GroupRepository,
    writer: &dyn StateFileWriter,
    names: &[String],
) -> Result<(), DomainError> {
    for name in names {
        let uc = EnableGroupUseCase::new(repo, writer);
        uc.execute(name)?;
        println!("Enabled: {name}");
    }
    Ok(())
}

pub fn disable(
    repo: &dyn GroupRepository,
    writer: &dyn StateFileWriter,
    names: &[String],
) -> Result<(), DomainError> {
    for name in names {
        let uc = DisableGroupUseCase::new(repo, writer);
        uc.execute(name)?;
        println!("Disabled: {name}");
    }
    Ok(())
}

pub fn status(repo: &dyn GroupRepository) -> Result<(), DomainError> {
    let active_groups = repo.find_active()?;
    if active_groups.is_empty() {
        println!("No active groups.");
        return Ok(());
    }

    let refs: Vec<&_> = active_groups.iter().collect();
    let separator = if cfg!(windows) { ";" } else { ":" };
    let resolved = GroupPolicy::resolve(&refs, separator);

    println!(
        "Active groups: {}",
        active_groups
            .iter()
            .map(|g| g.name())
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!();
    println!(
        "Resolved environment ({} variables):",
        resolved.variables.len()
    );
    let mut sorted: Vec<_> = resolved.variables.iter().collect();
    sorted.sort_by_key(|(k, _)| k.as_str());
    for (key, value) in &sorted {
        println!("  {key} = {value}");
    }
    Ok(())
}

pub fn shell_init(config_dir: &Path, shell_type: &str) -> Result<(), DomainError> {
    let script = match shell_type {
        "bash" | "zsh" => generate_bash_hook(config_dir),
        "fish" => generate_fish_hook(config_dir),
        "pwsh" | "powershell" => generate_powershell_hook(config_dir),
        _ => {
            return Err(DomainError::InvalidVariableKey(format!(
                "unsupported shell: {shell_type}. Use: bash, zsh, fish, pwsh"
            )));
        }
    };
    print!("{script}");
    Ok(())
}

fn generate_bash_hook(config_dir: &Path) -> String {
    let state_file = config_dir.join("active.env");
    let sf = state_file.display();
    format!(
        r#"# envshelf shell hook (bash/zsh)
__envshelf_state_file="{sf}"
__envshelf_last_mtime=0

__envshelf_apply() {{
    local f="$__envshelf_state_file"
    [[ -f "$f" ]] || return 0

    # zsh does not word-split unquoted expansions by default; we rely on it below.
    if [ -n "${{ZSH_VERSION:-}}" ]; then setopt localoptions shwordsplit; fi

    local key _vn _had _cur _incoming
    _incoming=$(sed -n 's/^__ENVSHELF_MANAGED_KEYS="\(.*\)"$/\1/p' "$f" | head -1)

    # 1) restore keys managed last round to their pre-envshelf value
    if [[ -n "${{__ENVSHELF_MANAGED_KEYS:-}}" ]]; then
        for key in $__ENVSHELF_MANAGED_KEYS; do
            _vn="__ENVSHELF_HAD_$key";  eval "_had=\"\$$_vn\""
            if [[ "$_had" == "1" ]]; then
                _vn="__ENVSHELF_ORIG_$key"; eval "_cur=\"\$$_vn\""
                eval "export $key=\"\$_cur\""
            else
                unset "$key" 2>/dev/null
            fi
        done
    fi

    # 2) remember pristine originals the first time a key is managed
    for key in $_incoming; do
        _vn="__ENVSHELF_HAD_$key"; eval "_had=\"\$$_vn\""
        if [[ -z "$_had" ]]; then
            _vn="$key"
            if eval "[[ -n \"\${{$_vn+x}}\" ]]"; then
                eval "_cur=\"\$$_vn\""
                eval "__ENVSHELF_HAD_$key=1"
                eval "__ENVSHELF_ORIG_$key=\"\$_cur\""
            else
                eval "__ENVSHELF_HAD_$key=0"
                eval "__ENVSHELF_ORIG_$key=''"
            fi
        fi
    done

    source "$f"
}}

__envshelf_hook() {{
    local f="$__envshelf_state_file"
    [[ -f "$f" ]] || return 0
    local mtime
    # Probe the option instead of trusting $OSTYPE: GNU stat (Linux, or macOS
    # with coreutils installed) takes -c, BSD stat (stock macOS) takes -f.
    # Selecting by OS silently yields 0 on macOS + GNU coreutils, which disables
    # live reload entirely.
    mtime=$(stat -c %Y "$f" 2>/dev/null || stat -f %m "$f" 2>/dev/null || echo 0)
    if [[ "$mtime" != "$__envshelf_last_mtime" ]]; then
        __envshelf_apply
        __envshelf_last_mtime="$mtime"
    fi
}}

if [[ -n "$ZSH_VERSION" ]]; then
    autoload -Uz add-zsh-hook
    add-zsh-hook precmd __envshelf_hook
else
    if [[ -z "$PROMPT_COMMAND" ]]; then
        PROMPT_COMMAND="__envshelf_hook"
    else
        PROMPT_COMMAND="__envshelf_hook;$PROMPT_COMMAND"
    fi
fi

# Initial load
__envshelf_hook
"#
    )
}

fn generate_fish_hook(config_dir: &Path) -> String {
    let state_file = config_dir.join("active.fish");
    let sf = state_file.display();
    format!(
        r#"# envshelf shell hook (fish)
set -g __envshelf_state_file "{sf}"
set -g __envshelf_last_mtime 0

function __envshelf_apply
    set -l f $__envshelf_state_file
    test -f $f; or return 0

    # keys this state file will manage, read from its marker line
    set -l incoming
    for line in (cat $f)
        if string match -q '# __ENVSHELF_INCOMING_KEYS*' -- $line
            set -l rest (string replace -r '^# __ENVSHELF_INCOMING_KEYS\s*' '' -- $line)
            set incoming (string split ' ' -- $rest | string match -v '')
            break
        end
    end

    # 1) restore keys managed last round to their pre-envshelf value
    if set -q __ENVSHELF_MANAGED_KEYS
        for key in $__ENVSHELF_MANAGED_KEYS
            set -l hv "__ENVSHELF_HAD_$key"
            set -l ov "__ENVSHELF_ORIG_$key"
            if test "$$hv" = "1"
                set -gx $key $$ov
            else
                set -e $key
            end
        end
    end

    # 2) remember pristine originals the first time a key is managed
    for key in $incoming
        set -l hv "__ENVSHELF_HAD_$key"
        if not set -q $hv
            if set -q $key
                set -gx $hv 1
                set -l ov "__ENVSHELF_ORIG_$key"
                set -gx $ov $$key
            else
                set -gx $hv 0
                set -l ov "__ENVSHELF_ORIG_$key"
                set -gx $ov ''
            end
        end
    end

    source $f
end

function __envshelf_hook --on-event fish_prompt
    test -f $__envshelf_state_file; or return 0
    set -l mtime (stat -c %Y $__envshelf_state_file 2>/dev/null; or stat -f %m $__envshelf_state_file 2>/dev/null; or echo 0)
    if test "$mtime" != "$__envshelf_last_mtime"
        __envshelf_apply
        set -g __envshelf_last_mtime $mtime
    end
end

# Initial load
__envshelf_hook
"#
    )
}

fn generate_powershell_hook(config_dir: &Path) -> String {
    let state_file = config_dir.join("active.ps1");
    let sf = state_file.display();
    format!(
        r#"# envshelf shell hook (PowerShell)
$global:__envshelf_stateFile = "{sf}"
$global:__envshelf_lastMtime = [datetime]::MinValue

function global:__envshelf_apply {{
    $f = $global:__envshelf_stateFile
    if (-not (Test-Path $f)) {{ return }}

    # keys the incoming state file will manage
    $incoming = @()
    foreach ($line in (Get-Content $f)) {{
        # The writer emits a comment-prefixed, comma-separated marker line.
        # Keep this in sync with the hook injected by src-tauri/src/lib.rs.
        if ($line -match '^# __ENVSHELF_INCOMING_KEYS ?(.*)$') {{
            $incoming = $matches[1].Split(',', [System.StringSplitOptions]::RemoveEmptyEntries)
            break
        }}
    }}

    # 1) restore the previous round's keys to their pre-envshelf value
    if ($env:__ENVSHELF_MANAGED_KEYS) {{
        foreach ($key in ($env:__ENVSHELF_MANAGED_KEYS -split ',')) {{
            if (-not $key) {{ continue }}
            $had = [Environment]::GetEnvironmentVariable("__ENVSHELF_HAD_$key")
            if ($had -eq '1') {{
                $orig = [Environment]::GetEnvironmentVariable("__ENVSHELF_ORIG_$key")
                Set-Item "Env:\$key" $orig
            }} else {{
                Remove-Item "Env:\$key" -ErrorAction SilentlyContinue
            }}
        }}
    }}

    # 2) remember pristine originals the first time a key is managed
    foreach ($key in $incoming) {{
        if (-not $key) {{ continue }}
        $hadName = "__ENVSHELF_HAD_$key"
        if ($null -eq [Environment]::GetEnvironmentVariable($hadName)) {{
            $cur = [Environment]::GetEnvironmentVariable($key)
            if ($null -ne $cur) {{
                Set-Item "Env:\$hadName" '1'
                Set-Item "Env:\__ENVSHELF_ORIG_$key" $cur
            }} else {{
                Set-Item "Env:\$hadName" '0'
                Set-Item "Env:\__ENVSHELF_ORIG_$key" ''
            }}
        }}
    }}

    . $f
}}

function global:__envshelf_hook {{
    if (-not (Test-Path $global:__envshelf_stateFile)) {{ return }}
    $mt = (Get-Item $global:__envshelf_stateFile).LastWriteTimeUtc
    if ($mt -ne $global:__envshelf_lastMtime) {{
        __envshelf_apply
        $global:__envshelf_lastMtime = $mt
    }}
}}

# Inject into prompt
$__envshelf_originalPrompt = $function:prompt
function global:prompt {{
    __envshelf_hook
    & $global:__envshelf_originalPrompt
}}

# Initial load
__envshelf_hook
"#
    )
}

/// Parse "KEY=VALUE" with optional "+KEY=VALUE" (prepend) or "KEY+=VALUE" (append) syntax.
fn parse_var_assignment(s: &str) -> Result<(String, String, PathMode), DomainError> {
    if let Some(rest) = s.strip_prefix('+') {
        // +KEY=VALUE -> prepend
        let (key, value) = split_kv(rest)?;
        return Ok((key, value, PathMode::Prepend));
    }
    if let Some(idx) = s.find("+=") {
        // KEY+=VALUE -> append
        let key = s[..idx].to_string();
        let value = s[idx + 2..].to_string();
        if key.is_empty() {
            return Err(DomainError::EmptyVariableKey);
        }
        return Ok((key, value, PathMode::Append));
    }
    let (key, value) = split_kv(s)?;
    Ok((key, value, PathMode::Override))
}

fn split_kv(s: &str) -> Result<(String, String), DomainError> {
    let idx = s
        .find('=')
        .ok_or_else(|| DomainError::InvalidVariableKey(format!("expected KEY=VALUE, got: {s}")))?;
    let key = s[..idx].to_string();
    let value = s[idx + 1..].to_string();
    if key.is_empty() {
        return Err(DomainError::EmptyVariableKey);
    }
    Ok((key, value))
}

pub fn export_config(
    repo: &dyn GroupRepository,
    output: Option<&Path>,
    filter: Option<&[String]>,
) -> Result<(), DomainError> {
    let uc = ExportImportUseCase::new(repo);
    let data = uc.export(filter)?;
    let json = serde_json::to_string_pretty(&data)
        .map_err(|e| DomainError::InvalidVariableKey(format!("serialization error: {e}")))?;

    match output {
        Some(path) => {
            fs::write(path, &json).map_err(|e| {
                DomainError::GroupNotFound(format!("failed to write export file: {e}"))
            })?;
            println!(
                "Exported {} group(s) to: {}",
                data.groups.len(),
                path.display()
            );
        }
        None => {
            println!("{json}");
        }
    }
    Ok(())
}

pub fn import_config(
    repo: &dyn GroupRepository,
    file: &Path,
    mode: &str,
    groups: Vec<String>,
    dry_run: bool,
) -> Result<(), DomainError> {
    let content = fs::read_to_string(file)
        .map_err(|e| DomainError::GroupNotFound(format!("failed to read import file: {e}")))?;
    let data: ExportData = serde_json::from_str(&content).map_err(|e| {
        DomainError::InvalidImportOption(format!("invalid import file format: {e}"))
    })?;

    let uc = ExportImportUseCase::new(repo);
    let options = ImportOptions {
        mode: ImportMode::parse(mode)?,
        groups: if groups.is_empty() {
            None
        } else {
            Some(groups)
        },
    };

    // Preview first: the same code path backs `--dry-run` and the GUI dialog, so
    // what the user selects is exactly what gets migrated.
    let preview = uc.preview(&data)?;
    println!(
        "Config file version {}, {} environment(s):",
        preview.version,
        preview.groups.len()
    );
    println!(
        "{:<24} {:<8} {:<10} {:<8} DESCRIPTION",
        "NAME", "VARS", "HOSTS", "EXISTS"
    );
    println!("{}", "-".repeat(80));
    for g in &preview.groups {
        println!(
            "{:<24} {:<8} {:<10} {:<8} {}",
            g.name,
            g.variable_count,
            g.hosts_count,
            if g.exists { "yes" } else { "no" },
            g.description
        );
    }

    if dry_run {
        println!(
            "Dry run: nothing written (mode '{}').",
            options.mode.as_str()
        );
        return Ok(());
    }

    let result = uc.import(&data, &options)?;
    println!(
        "Import complete (mode '{}'): {} imported, {} overwritten, {} skipped, {} renamed, {} failed",
        options.mode.as_str(),
        result.imported,
        result.overwritten,
        result.skipped,
        result.renamed.len(),
        result.failed.len()
    );
    for r in &result.renamed {
        println!("  renamed: {} -> {}", r.from, r.to);
    }
    for f in &result.failed {
        println!("  failed: {} ({})", f.name, f.reason);
    }
    Ok(())
}

// --- Hosts commands ---

pub fn hosts_add(
    repo: &dyn GroupRepository,
    group: &str,
    ip: &str,
    hostname: &str,
) -> Result<(), DomainError> {
    let uc = ManageGroupUseCase::new(repo);
    uc.add_hosts_entry(AddHostsEntryRequest {
        group_name: group.to_string(),
        ip: ip.to_string(),
        hostname: hostname.to_string(),
    })?;
    println!("Added {ip} {hostname} to group '{group}'");
    Ok(())
}

pub fn hosts_remove(
    repo: &dyn GroupRepository,
    group: &str,
    hostname: &str,
) -> Result<(), DomainError> {
    let uc = ManageGroupUseCase::new(repo);
    uc.remove_hosts_entry(group, hostname)?;
    println!("Removed {hostname} from group '{group}'");
    Ok(())
}

pub fn hosts_sync(repo: &dyn GroupRepository) -> Result<(), DomainError> {
    use envshelf_application::port::HostsFileWriter;
    use envshelf_infrastructure::SystemHostsFileWriter;

    let active_groups = repo.find_active()?;
    // An environment can carry hosts entries regardless of its (legacy) kind.
    let hosts_entries: Vec<_> = active_groups
        .iter()
        .flat_map(|g| g.hosts_entries().iter().cloned())
        .collect();

    let writer = SystemHostsFileWriter::new();
    if hosts_entries.is_empty() {
        writer.clear_managed()?;
        println!("Cleared managed hosts entries.");
    } else {
        writer.apply_hosts(&hosts_entries)?;
        println!(
            "Synced {} hosts entries to system file.",
            hosts_entries.len()
        );
    }
    Ok(())
}
