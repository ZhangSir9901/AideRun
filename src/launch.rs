// AideRun - Antigravity IDE 主程序启动、多开窗口、隔离实例、便携终端与快捷方式模块

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

use crate::bootstrap::ensure_portable_ready;
use crate::clean::{run_clean_with_opts, run_smart_daily_clean_if_due, CleanLevel};
use crate::config::LauncherConfig;
use crate::console::CREATE_NO_WINDOW;
use crate::env::{apply_env_to_command, build_isolated_env};
use crate::paths::PortablePaths;
use crate::proxy::resolve_and_sync_proxy;
use crate::relocate::auto_relocate_portable_env;
use crate::scoop_heal::auto_heal_scoop_if_needed;

const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// 静默模式准备环境并拉起 Antigravity IDE.exe
pub fn launch_ide(paths: &PortablePaths, cfg: &LauncherConfig, pass_args: &[String]) -> Result<()> {
    let wait_clean = cfg.launch.auto_clean_on_exit || cfg.launch.smart_clean;
    let effective_args = resolve_default_pass_args(paths, cfg, pass_args);
    spawn_ide_profile(
        paths,
        cfg,
        &paths.user_data_dir,
        &paths.crash_dumps_dir,
        &paths.extensions_dir,
        &effective_args,
        wait_clean,
    )
}

/// 非阻塞启动主环境或新项目窗口（供面板与系统托盘多开调用，支持 `--new-window`）
pub fn launch_ide_new_window(
    paths: &PortablePaths,
    cfg: &LauncherConfig,
    target_path: Option<&Path>,
    force_new_window: bool,
) -> Result<()> {
    let mut args = Vec::<String>::new();
    if force_new_window {
        args.push("--new-window".to_string());
    }
    if let Some(target) = target_path {
        args.push(target.display().to_string());
    }
    spawn_ide_profile(
        paths,
        cfg,
        &paths.user_data_dir,
        &paths.crash_dumps_dir,
        &paths.extensions_dir,
        &args,
        false,
    )
}

/// 启动完全隔离双开实例（独立 user-data 与 crash-dumps，位于 `data/instances/<name>/`）
pub fn launch_ide_isolated_instance(
    paths: &PortablePaths,
    cfg: &LauncherConfig,
    instance_name: &str,
    share_extensions: bool,
    target_path: Option<&Path>,
) -> Result<String> {
    let safe_name = sanitize_instance_name(instance_name);
    if safe_name.is_empty() {
        anyhow::bail!("实例名称不能为空且仅支持字母、数字、连字符或下划线");
    }

    let inst_root = paths.data_dir.join("instances").join(&safe_name);
    let user_data = inst_root.join("user-data");
    let crash_dumps = inst_root.join("crash-dumps");
    let ext_dir = if share_extensions {
        paths.extensions_dir.clone()
    } else {
        inst_root.join("extensions")
    };
    std::fs::create_dir_all(&user_data)?;
    std::fs::create_dir_all(&crash_dumps)?;
    std::fs::create_dir_all(&ext_dir)?;

    let mut args = vec!["--new-window".to_string()];
    if let Some(target) = target_path {
        args.push(target.display().to_string());
    }

    spawn_ide_profile(paths, cfg, &user_data, &crash_dumps, &ext_dir, &args, false)?;
    Ok(safe_name)
}

fn resolve_default_pass_args(
    paths: &PortablePaths,
    cfg: &LauncherConfig,
    pass_args: &[String],
) -> Vec<String> {
    if !pass_args.is_empty() {
        return pass_args.to_vec();
    }
    let ws_name = cfg.launch.default_workspace.trim();
    if !ws_name.is_empty() {
        let ws = paths.root.join(ws_name);
        if ws.exists() {
            return vec![ws.display().to_string()];
        }
    }
    Vec::new()
}

fn spawn_ide_profile(
    paths: &PortablePaths,
    cfg: &LauncherConfig,
    user_data_dir: &Path,
    crash_dumps_dir: &Path,
    extensions_dir: &Path,
    pass_args: &[String],
    wait_for_exit: bool,
) -> Result<()> {
    // 1. 检测并自动完成首次便携环境部署
    ensure_portable_ready(paths, cfg, false)?;

    if !paths.ide_exe.is_file() {
        anyhow::bail!(
            "未在当前目录找到 Antigravity IDE.exe！\n目录: {}",
            paths.root.display()
        );
    }

    // 2. 跨盘符无感自愈（检测盘符/路径漂移并自动修复扩展、工作区、Git 凭据与 SQLite 索引）
    let _ = auto_relocate_portable_env(paths, &cfg.toolchain, false);
    if cfg.toolchain.auto_heal_scoop {
        let _ = auto_heal_scoop_if_needed(paths, false);
    }

    // 3. 强制关闭遥测开关并确保 projects 目录与新建路径锁定，确保启动前彻底静默且归口
    let _ = crate::bootstrap::enforce_disable_telemetry(paths);
    let _ = crate::bootstrap::ensure_projects_dir_and_defaults(paths);

    // 4. 只读系统代理探测，并优先升级伴生 HTTP 端口以原生兼容 Electron / Node.js / agy.exe
    let proxy = resolve_and_sync_proxy(&paths.proxy_config, &cfg.proxy)
        .map(|ep| crate::proxy::prefer_http_companion_endpoint(&ep));
    let env_vars = build_isolated_env(paths, cfg, proxy.as_ref());

    // 5. 仅在用户显式启用配置开关时创建桌面快捷方式（默认关闭，不写宿主机桌面）
    if cfg.launch.create_desktop_shortcut {
        let _ = create_desktop_shortcut(paths);
    }

    // 6. 组装 IDE 启动参数（注入原生 Electron --proxy-server 参数，彻底无需第三方 version.dll）
    let mut cmd = Command::new(&paths.ide_exe);
    cmd.current_dir(&paths.root);
    apply_env_to_command(&mut cmd, &env_vars);

    if cfg.proxy.inject_env {
        if let Some(ref ep) = proxy {
            let has_manual_proxy_flag = cfg
                .launch
                .extra_args
                .iter()
                .chain(pass_args.iter())
                .any(|a| a.starts_with("--proxy-server"));
            if !has_manual_proxy_flag {
                cmd.arg(format!("--proxy-server={}", ep.electron_proxy_server_arg()));
                cmd.arg("--proxy-bypass-list=<-loopback>");
            }
        }
    }

    if !cfg.launch.locale.trim().is_empty() {
        cmd.arg("--locale").arg(cfg.launch.locale.trim());
    }
    if cfg.launch.disable_gpu_disk_cache {
        cmd.arg("--disable-gpu-disk-cache");
    }
    cmd.arg("--crash-reporter-directory")
        .arg(crash_dumps_dir)
        .arg("--user-data-dir")
        .arg(user_data_dir)
        .arg("--extensions-dir")
        .arg(extensions_dir);

    for extra in &cfg.launch.extra_args {
        if !extra.trim().is_empty() {
            cmd.arg(extra);
        }
    }
    if !pass_args.is_empty() {
        cmd.args(pass_args);
    }

    let mut child = cmd
        .spawn()
        .with_context(|| format!("启动失败: {}", paths.ide_exe.display()))?;

    // 若开启智能清理或退出后自动清理，则等待主进程结束后静默扫尾（保护面板目录）
    if wait_for_exit {
        let _ = child.wait();
        if cfg.launch.smart_clean {
            let _ = run_smart_daily_clean_if_due(paths, cfg, true);
        } else {
            let _ = run_clean_with_opts(paths, &cfg.cleanup, CleanLevel::Light, false, true, false, true);
        }
    }

    Ok(())
}

/// 扫描 `projects/` 目录下的直属项目子文件夹（按名称排序；若目录不存在且环境已部署则自动新建）
pub fn list_project_folders(paths: &PortablePaths) -> Vec<(String, String)> {
    if !paths.projects_dir.is_dir() && (paths.data_dir.is_dir() || paths.ide_exe.is_file()) {
        let _ = std::fs::create_dir_all(&paths.projects_dir);
    }
    let mut list = Vec::new();
    let Ok(rd) = std::fs::read_dir(&paths.projects_dir) else {
        return list;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        list.push((name.to_string(), p.display().to_string()));
    }
    list.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));
    list
}

/// 强制在 `projects/` 目录下新建安全隔离的项目文件夹，同步锁定 IDE 默认新建/克隆路径
pub fn create_project_in_projects_dir(paths: &PortablePaths, raw_name: &str) -> Result<PathBuf> {
    let trimmed = raw_name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.ends_with('.')
        || trimmed.chars().count() > 80
        || trimmed.chars().any(|c| {
            c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
    {
        anyhow::bail!("项目名称不合法（不能为空，不得包含 \\ / : * ? \" < > | 等特殊字符）");
    }

    std::fs::create_dir_all(&paths.projects_dir)?;
    let target = paths.projects_dir.join(trimmed);
    if target.is_file() {
        anyhow::bail!("同名文件已存在，无法创建项目目录: {}", target.display());
    }
    if !target.is_dir() {
        std::fs::create_dir_all(&target)?;
    }

    let _ = crate::bootstrap::ensure_projects_dir_and_defaults(paths);
    Ok(target)
}

/// 从 `storage.json` 与只读打开的 `state.vscdb` 中采集 IDE 最近打开的项目列表（按最近顺序倒序、UTF-8 还原、去重过滤）
pub fn list_recent_projects(paths: &PortablePaths, max_items: usize) -> Vec<(String, String)> {
    let mut result = Vec::<(String, String)>::new();
    let mut seen = std::collections::HashSet::<String>::new();

    let norm_key = |p: &Path| -> String {
        dunce::simplified(p)
            .display()
            .to_string()
            .trim_end_matches(['\\', '/'])
            .to_ascii_lowercase()
    };

    let root_key = norm_key(&paths.root);
    let projects_root_key = norm_key(&paths.projects_dir);

    let mut try_push = |path: PathBuf, allow_workspace_file: bool| {
        if result.len() >= max_items {
            return;
        }
        let valid = if allow_workspace_file {
            path.is_dir() || path.is_file()
        } else {
            path.is_dir()
        };
        if !valid {
            return;
        }
        let clean = dunce::simplified(&path).to_path_buf();
        let key = norm_key(&clean);
        if key.is_empty() || key == root_key || key == projects_root_key {
            return;
        }
        if !seen.insert(key) {
            return;
        }
        let display_name = clean
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| clean.display().to_string());
        result.push((display_name, clean.display().to_string()));
    };

    // 1. 先检查 storage.json 里最后激活窗口（通常是最新的会话）
    let storage_json = paths
        .user_data_dir
        .join("User")
        .join("globalStorage")
        .join("storage.json");
    if storage_json.is_file() {
        if let Ok(raw) = std::fs::read_to_string(&storage_json) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(uri) = val
                    .pointer("/windowsState/lastActiveWindow/folder")
                    .and_then(|v| v.as_str())
                {
                    if let Some(p) = file_uri_to_windows_path(uri) {
                        try_push(p, false);
                    }
                }
            }
        }
    }

    // 2. 只读模式查询 state.vscdb 中的 history.recentlyOpenedPathsList
    if paths.state_vscdb.is_file() {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        if let Ok(conn) = rusqlite::Connection::open_with_flags(&paths.state_vscdb, flags) {
            let _ = conn.busy_timeout(std::time::Duration::from_millis(300));
            let raw_opt: Option<String> = conn
                .query_row(
                    "SELECT value FROM ItemTable WHERE key = 'history.recentlyOpenedPathsList'",
                    [],
                    |row| {
                        let val_ref = row.get_ref(0)?;
                        match val_ref {
                            rusqlite::types::ValueRef::Text(bytes)
                            | rusqlite::types::ValueRef::Blob(bytes) => {
                                Ok(String::from_utf8_lossy(bytes).into_owned())
                            }
                            _ => Ok(String::new()),
                        }
                    },
                )
                .ok()
                .filter(|s| !s.is_empty());

            if let Some(raw_json) = raw_opt {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw_json) {
                    if let Some(entries) = val.get("entries").and_then(|e| e.as_array()) {
                        for entry in entries {
                            if let Some(uri) = entry.get("folderUri").and_then(|v| v.as_str()) {
                                if let Some(p) = file_uri_to_windows_path(uri) {
                                    try_push(p, false);
                                }
                            } else if let Some(uri) = entry
                                .pointer("/workspace/configPath")
                                .and_then(|v| v.as_str())
                            {
                                if let Some(p) = file_uri_to_windows_path(uri) {
                                    try_push(p, true);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    result
}

/// 判断指定路径是否位于便携 `projects/` 目录之内
pub fn is_path_inside_projects_dir(paths: &PortablePaths, target: &str) -> bool {
    let proj_norm = dunce::simplified(&paths.projects_dir)
        .display()
        .to_string()
        .trim_end_matches(['\\', '/'])
        .to_ascii_lowercase();
    let target_norm = target.trim().trim_end_matches(['\\', '/']).to_ascii_lowercase();
    if proj_norm.is_empty() || target_norm.is_empty() {
        return false;
    }
    let prefix = format!("{proj_norm}\\");
    target_norm.starts_with(&prefix) || target_norm.starts_with(&format!("{proj_norm}/"))
}

/// 将 VS Code / Antigravity IDE 的 `file:///...` URI 百分号解码为标准 Windows 路径（完整保留 UTF-8 中文与空格）
pub fn file_uri_to_windows_path(uri: &str) -> Option<PathBuf> {
    let raw = uri.trim();
    let rest = raw
        .strip_prefix("file:///")
        .or_else(|| raw.strip_prefix("FILE:///"))?;
    let decoded = percent_decode_utf8(rest);
    let mut win_str = decoded.replace('/', "\\");
    // 将小写盘符前缀 `d:\...` 规范为 `D:\...`
    let bytes = win_str.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let upper = (bytes[0] as char).to_ascii_uppercase();
        win_str.replace_range(0..1, &upper.to_string());
    }
    // 去掉多余尾部反斜杠（盘符根 `D:\` 除外）
    while win_str.len() > 3 && win_str.ends_with('\\') {
        win_str.pop();
    }
    if win_str.is_empty() {
        None
    } else {
        Some(PathBuf::from(win_str))
    }
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// 列出 `data/instances/` 下已创建的独立多开实例名
pub fn list_isolated_instances(paths: &PortablePaths) -> Vec<String> {
    let inst_root = paths.data_dir.join("instances");
    let mut list = Vec::new();
    let Ok(rd) = std::fs::read_dir(&inst_root) else {
        return list;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                list.push(name.to_string());
            }
        }
    }
    list.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
    list
}

/// 清洗并校验多开实例名称（防止路径穿越与非法字符）
pub fn sanitize_instance_name(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(32)
        .collect()
}

/// 打开已注入完整便携隔离环境变量的交互式终端（CLI 阻塞模式）
pub fn open_portable_shell(
    paths: &PortablePaths,
    cfg: &LauncherConfig,
    use_powershell: bool,
) -> Result<()> {
    let mut cmd = prepare_shell_command(paths, cfg, use_powershell)?;
    println!("[*] 已启动独立便携开发终端（输入 exit 退出返回）。");
    let _ = cmd.status()?;
    Ok(())
}

/// 在独立新控制台窗口启动已注入便携环境的终端（GUI 非阻塞模式）
pub fn spawn_portable_shell_window(
    paths: &PortablePaths,
    cfg: &LauncherConfig,
    use_powershell: bool,
) -> Result<()> {
    let mut cmd = prepare_shell_command(paths, cfg, use_powershell)?;
    cmd.creation_flags(CREATE_NEW_CONSOLE);
    cmd.spawn().context("启动便携开发终端窗口失败")?;
    Ok(())
}

fn prepare_shell_command(
    paths: &PortablePaths,
    cfg: &LauncherConfig,
    use_powershell: bool,
) -> Result<Command> {
    ensure_portable_ready(paths, cfg, false)?;
    let _ = crate::bootstrap::ensure_projects_dir_and_defaults(paths);
    let _ = auto_relocate_portable_env(paths, &cfg.toolchain, false);
    if cfg.toolchain.auto_heal_scoop {
        let _ = auto_heal_scoop_if_needed(paths, false);
    }
    let proxy = resolve_and_sync_proxy(&paths.proxy_config, &cfg.proxy);
    let env_vars = build_isolated_env(paths, cfg, proxy.as_ref());

    let mut cmd = if use_powershell {
        let mut c = Command::new("powershell.exe");
        c.args([
            "-NoExit",
            "-Command",
            "$Host.UI.RawUI.WindowTitle = 'AideRun Portable PowerShell'",
        ]);
        c
    } else {
        let mut c = Command::new("cmd.exe");
        c.args(["/K", "title AideRun Portable Console"]);
        c
    };
    let work_dir = if paths.projects_dir.is_dir() {
        &paths.projects_dir
    } else {
        &paths.root
    };
    cmd.current_dir(work_dir);
    apply_env_to_command(&mut cmd, &env_vars);
    Ok(cmd)
}

/// 弹出 Windows 原生目录选择器（供面板多开选择任意项目目录）
pub fn pick_folder_dialog(title: &str, initial_dir: &Path) -> Option<PathBuf> {
    let init = initial_dir.display().to_string().replace('\'', "''");
    let ttl = title.replace('\'', "''");
    let script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
         Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
         $d.Description = '{ttl}'; \
         if (Test-Path '{init}') {{ $d.SelectedPath = '{init}' }}; \
         if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.SelectedPath }}"
    );
    run_sta_picker_powershell(&script).map(PathBuf::from)
}

/// 弹出 Windows 原生文件选择器（供面板选择本地 Antigravity IDE 安装包升级）
pub fn pick_installer_file_dialog(initial_dir: &Path) -> Option<PathBuf> {
    let init = initial_dir.display().to_string().replace('\'', "''");
    let script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
         Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Title = '选择官方 Antigravity IDE 安装包或压缩包'; \
         $d.Filter = 'IDE 安装包 (*.exe;*.zip;*.7z)|*.exe;*.zip;*.7z|全部文件 (*.*)|*.*'; \
         if (Test-Path '{init}') {{ $d.InitialDirectory = '{init}' }}; \
         if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.FileName }}"
    );
    run_sta_picker_powershell(&script).map(PathBuf::from)
}

fn run_sta_picker_powershell(script: &str) -> Option<String> {
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// 按需在当前用户桌面创建或刷新指向 AideRun.exe 的快捷方式（优先使用嵌入官方全彩图标）
pub fn create_desktop_shortcut(paths: &PortablePaths) -> Result<()> {
    let exe_str = paths.self_exe.display().to_string().replace('\'', "''");
    let root_str = paths.root.display().to_string().replace('\'', "''");
    let icon_str = format!("{exe_str}, 0");

    let ps_script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $lnk = $ws.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) 'Antigravity便携版.lnk')); \
         $lnk.TargetPath = '{exe_str}'; \
         $lnk.WorkingDirectory = '{root_str}'; \
         $lnk.Description = 'Antigravity IDE Portable (AideRun)'; \
         $lnk.IconLocation = '{icon_str}'; \
         $lnk.Save()"
    );

    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .context("调用 WScript.Shell 创建桌面快捷方式失败")?;

    if !output.status.success() {
        anyhow::bail!(
            "创建快捷方式失败: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use rusqlite::{params, Connection};

    use super::{
        create_project_in_projects_dir, file_uri_to_windows_path, is_path_inside_projects_dir,
        list_recent_projects, sanitize_instance_name,
    };
    use crate::paths::PortablePaths;

    #[test]
    fn sanitizes_instance_names_safely() {
        assert_eq!(sanitize_instance_name("work-01"), "work-01");
        assert_eq!(sanitize_instance_name(" ../evil\\dir "), "evildir");
        assert_eq!(sanitize_instance_name("   "), "");
    }

    #[test]
    fn decodes_file_uri_with_chinese_and_spaces() {
        let p1 = file_uri_to_windows_path(
            "file:///d%3A/Antigravity%20IDE/projects/2616%E7%A6%8F%E7%89%B9%E4%B8%93%E7%89%88",
        )
        .unwrap();
        assert_eq!(p1, Path::new(r"D:\Antigravity IDE\projects\2616福特专版"));

        let p2 = file_uri_to_windows_path(
            "file:///d%3A/Antigravity%20IDE/projects/Phantom%20Matrix/",
        )
        .unwrap();
        assert_eq!(p2, Path::new(r"D:\Antigravity IDE\projects\Phantom Matrix"));

        assert!(file_uri_to_windows_path("vscode-remote://ssh-remote+host/app").is_none());
    }

    #[test]
    fn lists_recent_projects_from_state_vscdb_and_creates_project_safely() {
        let tmp = std::env::temp_dir().join(format!("aiderun_recent_proj_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let paths = PortablePaths::from_root(tmp.clone(), tmp.join("AideRun.exe"));

        // 自动新建 projects/<name> 并拦截非法名称
        assert!(create_project_in_projects_dir(&paths, "../escape").is_err());
        assert!(create_project_in_projects_dir(&paths, "   ").is_err());
        let created = create_project_in_projects_dir(&paths, "测试项目 Alpha").unwrap();
        assert!(created.is_dir());
        assert!(is_path_inside_projects_dir(&paths, &created.display().to_string()));

        let ext_proj = tmp.join("external_repo");
        std::fs::create_dir_all(&ext_proj).unwrap();
        assert!(!is_path_inside_projects_dir(&paths, &ext_proj.display().to_string()));

        // 写入模拟 state.vscdb：包含 projects 自身、外部目录、重复目录、已不存在目录
        std::fs::create_dir_all(paths.state_vscdb.parent().unwrap()).unwrap();
        let to_uri = |p: &Path| -> String {
            let s = dunce::simplified(p)
                .display()
                .to_string()
                .replace('\\', "/");
            let mut enc = String::new();
            for b in s.as_bytes() {
                match b {
                    b':' => enc.push_str("%3A"),
                    b' ' => enc.push_str("%20"),
                    0x80..=0xFF => enc.push_str(&format!("%{:02X}", b)),
                    _ => enc.push(*b as char),
                }
            }
            format!("file:///{enc}")
        };

        let entries_json = serde_json::json!({
            "entries": [
                { "folderUri": to_uri(&paths.projects_dir) },
                { "folderUri": to_uri(&ext_proj) },
                { "folderUri": to_uri(&created) },
                { "folderUri": to_uri(&ext_proj) },
                { "folderUri": to_uri(&tmp.join("ghost_deleted_dir")) }
            ]
        })
        .to_string();

        {
            let conn = Connection::open(&paths.state_vscdb).unwrap();
            conn.execute_batch("CREATE TABLE ItemTable (key TEXT PRIMARY KEY, value BLOB);")
                .unwrap();
            conn.execute(
                "INSERT INTO ItemTable (key, value) VALUES (?1, ?2)",
                params!["history.recentlyOpenedPathsList", entries_json.as_bytes()],
            )
            .unwrap();
        }

        let recent = list_recent_projects(&paths, 20);
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].0, "external_repo");
        assert_eq!(recent[1].0, "测试项目 Alpha");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
