//! Local semantic workflow recorder & replayer.
//! Saves multiple named workflows under `workflows/*.json` (never silently overwrites).
//! Records reversible UIA toggle/radio/tab changes (works with or without `AutomationId`).
//! Records no keyboard input, values, images, transient element ids or coordinates.
use crate::{companion::AppDeps, confirm::{ConfirmOutcome, ConfirmRequest}};
use anyhow::{Context, Result, ensure};
use buadive_uia::{UiAction, UiSnapshot, UiaEngine};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, Ordering},
    time::Duration,
};
use tokio::time::sleep;

static COUNTDOWN: AtomicU8 = AtomicU8::new(0);
static STEP: AtomicU8 = AtomicU8::new(0);

pub fn progress() -> Option<String> {
    let label = status()?;
    let step = STEP.load(Ordering::Acquire);
    Some(if step > 0 { format!("{label} · step {step}") }
        else { format!("{label} · {} s", COUNTDOWN.load(Ordering::Acquire)) })
}

pub fn preview_steps(path: &Path) -> Result<Vec<String>> {
    ensure!(std::fs::metadata(path)?.len() < 65536);
    let flow: Workflow = serde_json::from_slice(&std::fs::read(path)?)?;
    ensure!(flow.version == 1 && (1..=32).contains(&flow.steps.len()));
    Ok(flow.steps.iter().map(|step| {
        let verb = match step.after {
            State::Checked(true) => "Check",
            State::Checked(false) => "Uncheck",
            State::Selected(true) => "Select",
            State::Selected(false) => "Deselect",
        };
        format!("{verb} {}", step.target.name)
    }).collect())
}

static MODE: AtomicU8 = AtomicU8::new(0);

pub fn status() -> Option<&'static str> {
    match MODE.load(Ordering::Acquire) {
        1 => Some("Recording controls"),
        2 => Some("Replaying controls"),
        3 => Some("Focus target app"),
        _ => None,
    }
}

struct Session;
impl Drop for Session {
    fn drop(&mut self) {
        STEP.store(0, Ordering::Release);
        MODE.store(0, Ordering::Release);
        crate::notch::wake();
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Selector {
    role: String,
    name: String,
    #[serde(default)]
    automation: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum State {
    Checked(bool),
    Selected(bool),
}

type Controls = BTreeMap<Selector, Option<(String, State)>>;

#[derive(Debug, Serialize, Deserialize)]
struct Step {
    target: Selector,
    after: State,
}

#[derive(Serialize, Deserialize)]
struct Workflow {
    version: u8,
    #[serde(default)]
    label: String,
    process: String,
    class: String,
    steps: Vec<Step>,
}

/// Summary of a saved workflow shown in the Settings -> Workflows panel.
#[derive(Clone, Debug)]
pub struct SavedWorkflow {
    pub label: String,
    pub process: String,
    pub steps: usize,
    pub path: PathBuf,
}

fn workflows_dir() -> PathBuf {
    buadive_core::AppConfig::config_path().with_file_name("workflows")
}

fn legacy_workflow_path() -> PathBuf {
    buadive_core::AppConfig::config_path().with_file_name("workflow-v1.json")
}

fn slugify(value: &str) -> String {
    let mut out: String = value
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    out.trim_matches('-').chars().take(36).collect()
}

pub fn list_workflows() -> Vec<SavedWorkflow> {
    let mut items = Vec::new();
    let dir = workflows_dir();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Some(info) = read_summary(&p) {
                items.push(info);
            }
        }
    }
    let legacy = legacy_workflow_path();
    if legacy.is_file() {
        if let Some(info) = read_summary(&legacy) {
            items.push(info);
        }
    }
    items.sort_by(|a, b| b.path.cmp(&a.path));
    items
}

fn read_summary(path: &Path) -> Option<SavedWorkflow> {
    if std::fs::metadata(path).ok()?.len() >= 65536 {
        return None;
    }
    let flow: Workflow = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if flow.version != 1 || flow.steps.is_empty() {
        return None;
    }
    let label = if flow.label.trim().is_empty() {
        format!("{} ({} steps)", flow.process, flow.steps.len())
    } else {
        flow.label
    };
    Some(SavedWorkflow {
        label,
        process: flow.process,
        steps: flow.steps.len(),
        path: path.to_path_buf(),
    })
}

pub fn delete_workflow(path: &Path) -> Result<()> {
    let dir = workflows_dir();
    let legacy = legacy_workflow_path();
    ensure!(
        path == legacy || path.parent() == Some(dir.as_path()),
        "Refusing to delete outside workflows folder"
    );
    if path.is_file() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

fn controls(view: &UiSnapshot) -> Controls {
    let mut map = Controls::new();
    for n in &view.nodes {
        if !n.is_enabled
            || n.name.trim().is_empty()
            || n.name.len() > 180
            || n.name.chars().any(char::is_control)
            || n.rect.is_empty()
        {
            continue;
        }
        let has = |word: &str| n.state.as_deref().unwrap_or("").split(',').any(|v| v == word);
        let state = if n.actions.contains(&UiAction::Toggle) {
            if has("checked") {
                State::Checked(true)
            } else if has("unchecked") {
                State::Checked(false)
            } else {
                continue;
            }
        } else if matches!(n.role.as_str(), "rad" | "tab") && n.actions.contains(&UiAction::Select) {
            State::Selected(has("selected"))
        } else {
            continue;
        };
        // Include AutomationId when present; otherwise allow unique (role, name) matching for Electron/web apps.
        let key = Selector {
            role: n.role.clone(),
            name: n.name.clone(),
            automation: n.automation_id.clone(),
        };
        map.entry(key)
            .and_modify(|v| *v = None)
            .or_insert(Some((n.id.clone(), state)));
    }
    map
}

/// Returns `(steps, skipped_burst)` instead of aborting the whole recording when 2 controls flip together.
fn changes(before: &Controls, after: &Controls) -> (Vec<Step>, bool) {
    let mut steps = Vec::new();
    for (key, entry) in after {
        let Some((_, state)) = entry else { continue };
        // Selecting another tab also deselects the previous one.
        if *state == State::Selected(false) {
            continue;
        }
        if let Some(Some((_, previous))) = before.get(key) {
            if previous != state {
                steps.push(Step {
                    target: key.clone(),
                    after: *state,
                });
            }
        }
    }
    if steps.len() > 1 {
        return (Vec::new(), true);
    }
    (steps, false)
}

pub async fn run(d: &AppDeps, record: bool) -> Result<String> {
    let target = if record {
        None
    } else {
        list_workflows().into_iter().next().map(|w| w.path)
    };
    run_path(d, record, target).await
}

pub async fn run_path(d: &AppDeps, record: bool, selected_path: Option<PathBuf>) -> Result<String> {
    run_raw(
        &d.hub,
        &d.voice,
        &d.harness,
        &d.config,
        record,
        selected_path,
        None,
    )
    .await
}

fn guard_raw(
    hub: &buadive_core::SteeringHub,
    voice: &buadive_voice::VoiceEngine,
    harness: &buadive_agent::AgentHarness,
    config: &parking_lot::RwLock<buadive_core::AppConfig>,
    epoch: u64,
) -> Result<()> {
    ensure!(
        !config.read().hide_notch
            && epoch == hub.cancel_epoch()
            && !harness.status().running
            && !voice.is_listening()
            && !crate::gemini_live::active(),
        "Workflow stopped"
    );
    Ok(())
}

async fn view_raw(
    hub: &buadive_core::SteeringHub,
    voice: &buadive_voice::VoiceEngine,
    harness: &buadive_agent::AgentHarness,
    config: &parking_lot::RwLock<buadive_core::AppConfig>,
    uia: &UiaEngine,
    epoch: u64,
    expected: Option<isize>,
) -> Result<UiSnapshot> {
    guard_raw(hub, voice, harness, config, epoch)?;
    let w = uia.foreground_window_info().await?;
    ensure!(
        !buadive_uia::is_self_window(&w)
            && !w.process_name.is_empty()
            && !config.read().is_app_excluded(&w.process_name, &w.title),
        "Choose an allowed application"
    );
    ensure!(expected.is_none_or(|id| id == w.hwnd), "Foreground changed");
    let snap = uia.snapshot_foreground(160).await?;
    ensure!(
        snap.window.hwnd == w.hwnd
            && snap.window.title == w.title
            && !snap.is_excluded_window
            && snap.window.process_name == w.process_name
            && snap.window.is_foreground,
        "Window changed"
    );
    guard_raw(hub, voice, harness, config, epoch)?;
    Ok(snap)
}

pub async fn run_raw(
    hub: &buadive_core::SteeringHub,
    voice: &buadive_voice::VoiceEngine,
    harness: &buadive_agent::AgentHarness,
    config: &parking_lot::RwLock<buadive_core::AppConfig>,
    record: bool,
    selected_path: Option<PathBuf>,
    name: Option<String>,
) -> Result<String> {
    let epoch = hub.cancel_epoch();
    guard_raw(hub, voice, harness, config, epoch)?;
    ensure!(!config.read().hide_notch, "Show the floating bar before starting");
    ensure!(
        MODE.compare_exchange(0, 3, Ordering::AcqRel, Ordering::Acquire).is_ok(),
        "Workflow busy"
    );
    let _session = Session;
    crate::notch::wake();
    let uia = UiaEngine::start()?;
    for remaining in (1u8..=40).rev() {
        COUNTDOWN.store(remaining.div_ceil(10), Ordering::Release);
        sleep(Duration::from_millis(100)).await;
        guard_raw(hub, voice, harness, config, epoch)?;
    }
    MODE.store(if record { 1 } else { 2 }, Ordering::Release);
    let initial = view_raw(hub, voice, harness, config, &uia, epoch, None).await?;
    let id = Some(initial.window.hwnd);

    if record {
        let mut flow = Workflow {
            version: 1,
            label: format!(
                "{} · {}",
                initial.window.process_name.trim_end_matches(".exe"),
                initial.window.title.chars().take(24).collect::<String>()
            ),
            process: initial.window.process_name.clone(),
            class: initial.window.class_name.clone(),
            steps: vec![],
        };
        if let Some(label) = name.filter(|text| !text.trim().is_empty()) {
            flow.label = label.trim().chars().take(60).collect();
        }
        let mut prev = controls(&initial);
        let mut skipped_bursts = 0usize;
        let end = tokio::time::Instant::now() + Duration::from_secs(15);
        while tokio::time::Instant::now() < end {
            COUNTDOWN.store(end.saturating_duration_since(tokio::time::Instant::now()).as_secs() as u8 + 1, Ordering::Release);
            sleep(Duration::from_millis(250)).await;
            guard_raw(hub, voice, harness, config, epoch)?;
            // Tolerate brief focus switches (e.g. notification toast) instead of losing everything.
            let Ok(snap) = view_raw(hub, voice, harness, config, &uia, epoch, id).await else {
                continue;
            };
            let next = controls(&snap);
            let (delta, burst) = changes(&prev, &next);
            if burst {
                skipped_bursts += 1;
            } else {
                flow.steps.extend(delta);
                ensure!(flow.steps.len() <= 32, "Too many changes (max 32)");
            }
            prev = next;
        }
        ensure!(!flow.steps.is_empty(), "No supported control changes detected");
        guard_raw(hub, voice, harness, config, epoch)?;
        let dir = workflows_dir();
        std::fs::create_dir_all(&dir)?;
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let slug = slugify(&flow.process);
        let dest = dir.join(format!("{}-{ts}.json", if slug.is_empty() { "flow" } else { &slug }));
        let temporary = dest.with_extension("pending");
        std::fs::write(&temporary, serde_json::to_vec_pretty(&flow)?)?;
        std::fs::rename(temporary, &dest)?;
        let note = if skipped_bursts > 0 {
            format!(" ({skipped_bursts} ambiguous burst skipped)")
        } else {
            String::new()
        };
        return Ok(format!("Saved '{}' ({} steps){note}", flow.label, flow.steps.len()));
    }

    let path = selected_path.context("Record a workflow first")?;
    ensure!(std::fs::metadata(&path).context("Record a workflow first")?.len() < 65536);
    let flow: Workflow = serde_json::from_slice(&std::fs::read(&path)?)?;
    ensure!(flow.version == 1 && (1..=32).contains(&flow.steps.len()));
    ensure!(
        flow.process == initial.window.process_name && flow.class == initial.window.class_name,
        "This workflow belongs to a different app"
    );
    for (number, step) in flow.steps.iter().enumerate() {
        STEP.store((number + 1) as u8, Ordering::Release);
        let description = match step.after {
            State::Checked(goal) => format!("Turn {} {}", step.target.name, if goal { "on" } else { "off" }),
            State::Selected(true) => format!("Select {}", step.target.name),
            State::Selected(false) => anyhow::bail!("Invalid selection"),
        };
        let resolve = |s: &UiSnapshot| -> Result<(String, State)> {
            ensure!(s.window.process_name == flow.process && s.window.class_name == flow.class);
            controls(s)
                .remove(&step.target)
                .flatten()
                .context("Control missing or ambiguous")
        };
        let prior = view_raw(hub, voice, harness, config, &uia, epoch, id).await?;
        let (_, state) = resolve(&prior)?;
        if state == step.after {
            continue;
        }
        ensure!(std::mem::discriminant(&state) == std::mem::discriminant(&step.after));
        let req = ConfirmRequest {
            action: description,
            target: prior.window.title.clone(),
            detail: format!("Replay a local workflow in {}", flow.process),
        };
        let approval =
            tokio::task::spawn_blocking(move || crate::confirm::request_human_confirmation(&req))
                .await?;
        ensure!(approval == ConfirmOutcome::Approved, "Replay cancelled");
        let current = view_raw(hub, voice, harness, config, &uia, epoch, id).await?;
        let (fresh, now) = resolve(&current)?;
        ensure!(
            current.window.title == prior.window.title && now == state,
            "Target changed during approval"
        );
        guard_raw(hub, voice, harness, config, epoch)?;
        let outcome = match step.after {
            State::Checked(_) => uia.toggle(&fresh).await?,
            State::Selected(_) => uia.select(&fresh).await?,
        };
        ensure!(outcome.used_pattern, "Native control unavailable");
        let mut verified = false;
        for _ in 0..8 {
            sleep(Duration::from_millis(120)).await;
            if resolve(&view_raw(hub, voice, harness, config, &uia, epoch, id).await?)?.1 == step.after {
                verified = true;
                break;
            }
        }
        ensure!(verified, "Step {} could not be verified", number + 1);
    }
    Ok(format!("Verified {} workflow steps", flow.steps.len()))
}

#[test]
fn workflow_deltas() {
    let selector = |v: &str| Selector {
        role: "checkbox".into(),
        name: v.into(),
        automation: v.into(),
    };
    let mut a = Controls::new();
    a.insert(selector("A"), Some(("e1".into(), State::Checked(false))));
    let mut b = a.clone();
    b.insert(selector("A"), Some(("e7".into(), State::Checked(true))));
    let (steps, burst) = changes(&a, &b);
    assert!(!burst && steps.len() == 1);
    assert!(!serde_json::to_string(&steps).unwrap().contains("e7"));
    // Multi-control bursts are skipped instead of aborting the entire recording.
    a.insert(selector("B"), Some(("e2".into(), State::Checked(false))));
    b.insert(selector("B"), Some(("e8".into(), State::Checked(true))));
    let (steps, burst) = changes(&a, &b);
    assert!(burst && steps.is_empty());
    a.insert(selector("B"), None);
    let (steps, burst) = changes(&a, &b);
    assert!(!burst && steps.len() == 1);
    let mut from = Controls::new();
    let mut to = Controls::new();
    for (title, prior) in [("first", true), ("second", false)] {
        from.insert(selector(title), Some((title.into(), State::Selected(prior))));
        to.insert(selector(title), Some((title.into(), State::Selected(!prior))));
    }
    let (selected, burst) = changes(&from, &to);
    assert!(!burst && selected.len() == 1);
    assert_eq!(selected[0].target.name, "second");
}

/// Hosted integration fixture. Only ever target the window created by this child.
#[cfg(windows)]
#[test]
fn workflow_windows_control() -> Result<()> {
    use std::os::windows::process::CommandExt;
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
    };
    struct Fixture(std::process::Child);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let script = r#"
        Add-Type -AssemblyName System.Windows.Forms
        $f=New-Object Windows.Forms.Form
        $f.Text='Glide isolated workflow fixture'
        $b=New-Object Windows.Forms.CheckBox
        $b.Name='showTotals'
        $b.Text='Show totals'
        $b.AccessibleName='Show totals'
        $f.Controls.Add($b)
        $f.Add_Shown({ [Console]::WriteLine($f.Handle.ToInt64()) })
        [Windows.Forms.Application]::Run($f)
    "#;
    let mut child = Fixture(
        Command::new("powershell.exe")
            .creation_flags(0x0800_0000)
            .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut line = String::new();
    BufReader::new(child.0.stdout.take().unwrap()).read_line(&mut line)?;
    let handle = line.trim().parse::<isize>()?;
    ensure!(handle != 0);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let uia = UiaEngine::start()?;
            // WinForms Shown can precede publication of the UIA subtree on CI.
            // Never operate on a substituted foreground window.
            let snap = tokio::time::timeout(Duration::from_secs(8), async {
                loop {
                    if let Ok(snap) = uia.snapshot_window(handle, 100).await
                        && snap.window.hwnd == handle
                        && snap.window.title == "Glide isolated workflow fixture"
                        && snap.nodes.iter().any(|node| node.name == "Show totals")
                    {
                        break snap;
                    }
                    sleep(Duration::from_millis(150)).await;
                }
            }).await.context("Workflow fixture window and checkbox did not become ready")?;
            let a = controls(&snap);
            let (key, (id, state)) = a
                .iter()
                .find_map(|(k, v)| {
                    if k.name == "Show totals" {
                        v.as_ref().map(|item| (k, item))
                    } else {
                        None
                    }
                })
                .context("Synthetic checkbox missing")?;
            ensure!(*state == State::Checked(false));
            ensure!(uia.toggle(id).await?.used_pattern);
            sleep(Duration::from_millis(300)).await;
            let b = controls(&uia.snapshot_window(handle, 100).await?);
            let (steps, burst) = changes(&a, &b);
            ensure!(!burst && steps.len() == 1 && steps[0].target == *key && steps[0].after == State::Checked(true));
            let fresh = b.get(key).unwrap().as_ref().unwrap();
            ensure!(uia.toggle(&fresh.0).await?.used_pattern);
            sleep(Duration::from_millis(300)).await;
            let c = controls(&uia.snapshot_window(handle, 100).await?);
            ensure!(c.get(key).unwrap().as_ref().unwrap().1 == State::Checked(false));
            Ok(())
        })
}
