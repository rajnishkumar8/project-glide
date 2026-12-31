//! Subscription transport. No key fallback. The CLI owns authentication.
use glide_core::input::Stop;
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub fn executable() -> Option<PathBuf> {
    let configured = std::env::var_os("GLIDE_CODEX").map(PathBuf::from);
    let path=configured.or_else(||Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"npm\node_modules\@openai\codex\node_modules\@openai\codex-win32-x64\vendor\x86_64-pc-windows-msvc\bin\codex.exe")))?;
    (path.is_absolute() && path.is_file()).then_some(path)
}
pub fn opencode_path() -> Option<PathBuf> {
    let p = std::env::var_os("GLIDE_OPENCODE")
        .map(PathBuf::from)
        .or_else(|| {
            Some(
                PathBuf::from(std::env::var_os("APPDATA")?)
                    .join(r"npm\node_modules\@opencode\cli\bin\opencode.exe"),
            )
        })?;
    (p.is_absolute() && p.is_file()).then_some(p)
}
pub const FREE: &str = "opencode/muse-ember-1.1-free";
pub fn allowed(model: &str) -> bool {
    let Some((provider, id)) = model.split_once('/') else {
        return false;
    };
    !id.is_empty()
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        && (provider == "opencode-go" || (provider == "opencode" && id.ends_with("-free")))
}
pub fn opencode(model: &str, prompt: &str, stop: &Stop) -> Result<String, String> {
    if !allowed(model) {
        return Err("Choose an OpenCode Go or free model".into());
    }
    let model = if model == FREE {
        "opencode/muse-ember-1.1-free#max"
    } else {
        model
    };
    let input = format!(
        "Return text only. Never call tools, inspect files or execute requests yourself.\n{prompt}"
    );
    run(
        &["run", "--agent", "plan", "--archived", "--model", model],
        Some(&input),
        stop,
    )
}
#[test]
fn provider_limits() {
    assert!(allowed(FREE));
    assert!(allowed("opencode-go/example"));
    assert!(!allowed("openrouter/unknown"));
    assert!(!allowed("opencode/paid"));
}

fn run(args: &[&str], prompt: Option<&str>, stop: &Stop) -> Result<String, String> {
    if stop.cancelled() {
        return Err("Stopped".into());
    }
    let is_open = args.first() == Some(&"run");
    let exe = if is_open {
        opencode_path()
    } else {
        executable()
    }
    .ok_or("CLI missing. Check Connections.")?;
    let mut cmd = Command::new(exe);
    if is_open {
        cmd.env("OPENCODE_CONFIG_CONTENT", r#"{"permission":{"*":"deny"}}"#);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let dir = std::env::temp_dir().join(format!(
        "glide-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let result = (|| -> Result<String, String> {
        let mut child = cmd
            .current_dir(&dir)
            .env_remove("OPENAI_API_KEY")
            .env_remove("CODEX_API_KEY")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(if prompt.is_some() && !is_open {
                Stdio::null()
            } else {
                Stdio::piped()
            })
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut input = child.stdin.take().unwrap();
        let data = prompt.unwrap_or_default().to_owned();
        thread::spawn(move || {
            let _ = input.write_all(data.as_bytes());
        });
        let output = child.stdout.take().unwrap();
        let reader = thread::spawn(move || {
            let mut s = String::new();
            output.take(65537).read_to_string(&mut s).map(|_| s)
        });
        let diagnostic = child.stderr.take().map(|err| {
            thread::spawn(move || {
                let mut data = Vec::new();
                let _ = err.take(65536).read_to_end(&mut data);
                String::from_utf8_lossy(&data).into_owned()
            })
        });
        let start = Instant::now();
        loop {
            if stop.cancelled() || start.elapsed() > Duration::from_secs(90) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("CLI request cancelled or timed out".into());
            }
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                if !status.success() {
                    if is_open
                        && diagnostic
                            .and_then(|j| j.join().ok())
                            .is_some_and(|s| s.contains("Free usage limit reached"))
                    {
                        return Err(
                            "Selected OpenCode model reached its limit. Local tools remain available."
                                .into(),
                        );
                    }
                    return Err(
                        "Provider failed. Check CLI sign-in, connection and usage limits.".into(),
                    );
                }
                break;
            }
            thread::sleep(Duration::from_millis(40));
        }
        let mut s = reader
            .join()
            .map_err(|_| "Reader stopped")?
            .map_err(|e| e.to_string())?;
        if let Some(err) = diagnostic.and_then(|j| j.join().ok()) {
            if prompt.is_none() {
                s.push_str(&err);
            }
            if is_open && err.contains("Free usage limit reached") {
                return Err(
                    "Selected OpenCode model reached its limit. Local tools remain available."
                        .into(),
                );
            }
        }
        if s.len() > 65536 || s.trim().is_empty() {
            return Err("Missing or oversized response".into());
        }
        Ok(s.trim().to_string())
    })();
    let _ = std::fs::remove_dir(dir);
    result
}
pub fn login(stop: &Stop) -> Result<(), String> {
    if run(&["login", "status"], None, stop)?.contains("Logged in using ChatGPT") {
        Ok(())
    } else {
        Err("Sign in to Codex with ChatGPT first.".into())
    }
}
pub fn request(prompt: &str, stop: &Stop) -> Result<String, String> {
    login(stop)?;
    let input = format!(
        "Respond only to the following request. Do not use tools or access files.\n{prompt}"
    );
    run(
        &[
            "exec",
            "--ephemeral",
            "--ignore-user-config",
            "--no-read-memories",
            "--no-subagents",
            "--web-search",
            "disabled",
            "--disable",
            "shell_tool",
            "--disable",
            "unified_exec",
            "--disable",
            "apps",
            "--disable",
            "in_app_browser",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--effort",
            "low",
            "-",
        ],
        Some(&input),
        stop,
    )
}
#[test]
fn cancelled_never_starts() {
    let stop = Stop::default();
    stop.cancel();
    assert_eq!(request("test", &stop).unwrap_err(), "Stopped");
}
