mod commands;
mod tray;

use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let new_dir = home.join(".envshelf");
    // Compat: fall back to the legacy envshelf directory when it still exists.
    if !new_dir.exists() && home.join(".envshelf").exists() {
        return home.join(".envshelf");
    }
    new_dir
}

pub fn run() {
    ensure_initialized();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_groups,
            commands::get_group_detail,
            commands::create_group,
            commands::delete_group,
            commands::duplicate_group,
            commands::enable_group,
            commands::disable_group,
            commands::set_variable,
            commands::remove_variable,
            commands::add_hosts_entry,
            commands::remove_hosts_entry,
            commands::sync_hosts,
            commands::get_status,
            commands::export_config,
            commands::preview_import,
            commands::import_config,
        ])
        .setup(|app| {
            tray::setup_tray(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn ensure_initialized() {
    let dir = config_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }

    #[cfg(windows)]
    inject_powershell_hook(&dir);
}

#[cfg(windows)]
fn inject_powershell_hook(config_dir: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    // CREATE_NO_WINDOW: without it every PowerShell call flashes a black console
    // window on top of the GUI.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let _ = Command::new("powershell")
        .args([
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            "Set-ExecutionPolicy RemoteSigned -Scope CurrentUser -Force",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let home = dirs::home_dir().unwrap_or_default();
    let docs = home.join("Documents");

    let profile_dirs = [docs.join("PowerShell"), docs.join("WindowsPowerShell")];

    for profile_dir in &profile_dirs {
        if std::fs::create_dir_all(profile_dir).is_err() {
            continue;
        }
        let profile = profile_dir.join("Microsoft.PowerShell_profile.ps1");
        let mut content = std::fs::read_to_string(&profile).unwrap_or_default();

        // Remove old-style hook (pipe approach that doesn't work) and any
        // legacy envtools hook block so the envshelf hook takes over cleanly.
        {
            let lines: Vec<&str> = content.lines().collect();
            let mut new_lines = Vec::new();
            let mut in_old_hook = false;
            for line in &lines {
                if line.contains(">>> envtools hook >>>") || line.contains(">>> envshelf hook >>>") {
                    in_old_hook = true;
                    continue;
                }
                if line.contains("<<< envtools hook <<<") || line.contains("<<< envshelf hook <<<") {
                    in_old_hook = false;
                    continue;
                }
                if !in_old_hook {
                    new_lines.push(*line);
                }
            }
            content = new_lines.join("\r\n");
        }

        if content.contains("__envshelf_hook") {
            continue;
        }
        let state_file = config_dir.join("active.ps1").display().to_string();
        let hook = format!(
            r#"
# >>> envshelf hook >>>
$global:__envshelf_stateFile = "{}"
$global:__envshelf_lastMtime = [datetime]::MinValue
function global:__envshelf_apply {{
    $f = $global:__envshelf_stateFile
    if (-not (Test-Path $f)) {{ return }}

    $incoming = @()
    foreach ($line in (Get-Content $f)) {{
        if ($line -match '^# __ENVSHELF_INCOMING_KEYS ?(.*)$') {{
            $incoming = $matches[1].Split(',', [System.StringSplitOptions]::RemoveEmptyEntries)
            break
        }}
    }}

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
$__envshelf_originalPrompt = $function:prompt
function global:prompt {{
    __envshelf_hook
    & $global:__envshelf_originalPrompt
}}
__envshelf_hook
# <<< envshelf hook <<<
"#,
            state_file
        );
        let new_content = format!("{content}{hook}");
        let _ = std::fs::write(&profile, new_content);
    }
}
