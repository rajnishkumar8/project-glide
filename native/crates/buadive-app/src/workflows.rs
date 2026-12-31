//! Local semantic recorder. Only reversible UIA state is eligible.
//! Record no keyboard input, values, images, transient element ids or coordinates.
use crate::{companion::AppDeps, confirm::{ConfirmOutcome, ConfirmRequest}};
use anyhow::{Result, ensure, Context};
use buadive_uia::{UiAction, UiSnapshot, UiaEngine};
use serde::{Serialize, Deserialize};
use std::{collections::BTreeMap, time::Duration};
use tokio::time::sleep;
use std::sync::atomic::{AtomicU8, Ordering};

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
        MODE.store(0, Ordering::Release);
        crate::notch::wake();
    }
}


#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Selector {
    role: String,
    name: String,
    automation: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum State { Checked(bool), Selected(bool) }

type Controls = BTreeMap<Selector, Option<(String, State)>>;
#[derive(Debug, Serialize, Deserialize)]
struct Step { target: Selector, after: State }
#[derive(Serialize, Deserialize)]
struct Workflow {
    version: u8,
    process: String,
    class: String,
    steps: Vec<Step>,
}

fn controls(view: &UiSnapshot) -> Controls {
    let mut map = Controls::new();
    for n in &view.nodes {
        if !n.is_enabled || n.name.trim().is_empty() || n.name.len()>180 || n.name.chars().any(char::is_control)
            || n.automation_id.is_empty() || n.rect.is_empty() { continue; }
        let has = |word: &str| n.state.as_deref().unwrap_or("").split(',').any(|v| v == word);
        let state = if n.actions.contains(&UiAction::Toggle) {
            if has("checked") { State::Checked(true) }
            else if has("unchecked") { State::Checked(false) }
            else { continue; }
        } else if matches!(n.role.as_str(),"rad" | "tab") && n.actions.contains(&UiAction::Select) {
            State::Selected(has("selected"))
        } else { continue };
        let key = Selector { role:n.role.clone(), name:n.name.clone(), automation:n.automation_id.clone() };
        map.entry(key).and_modify(|v| *v = None).or_insert(Some((n.id.clone(),state)));
    }
    map
}

fn changes(before: &Controls, after: &Controls) -> Result<Vec<Step>> {
    let mut steps = Vec::new();
    for (key, entry) in after {
        let Some((_, state)) = entry else { continue };
        // Selecting another tab also deselects the previous one.
        if *state == State::Selected(false) { continue; }
        if let Some(Some((_, previous))) = before.get(key) {
            if previous != state { steps.push(Step { target:key.clone(), after:*state }); }
        }
    }
    ensure!(steps.len() <= 1, "Several controls changed together. Record one change at a time.");
    Ok(steps)
}

fn guard(d: &AppDeps, epoch:u64) -> Result<()> {
    ensure!(!d.config.read().hide_notch && epoch == d.hub.cancel_epoch() && !d.harness.status().running
        && !d.voice.is_listening() && !crate::gemini_live::active(), "Workflow stopped");
    Ok(())
}

async fn view(d:&AppDeps, uia:&UiaEngine, epoch:u64, expected:Option<isize>) -> Result<UiSnapshot> {
    guard(d,epoch)?;
    let w = uia.foreground_window_info().await?;
    ensure!(!buadive_uia::is_self_window(&w) && !w.process_name.is_empty()
        && !d.config.read().is_app_excluded(&w.process_name,&w.title), "Choose an allowed application");
    ensure!(expected.is_none_or(|id| id==w.hwnd), "Foreground changed");
    let snap = uia.snapshot_foreground(160).await?;
    ensure!(snap.window.hwnd==w.hwnd && snap.window.title==w.title && !snap.is_excluded_window
        && snap.window.process_name==w.process_name && snap.window.is_foreground, "Window changed");
    guard(d,epoch)?;
    Ok(snap)
}

pub async fn run(d:&AppDeps, record:bool) -> Result<String> {
    let epoch=d.hub.cancel_epoch();
    guard(d,epoch)?;
    ensure!(!d.config.read().hide_notch, "Show the floating bar before starting");
    ensure!(MODE.compare_exchange(0,3,Ordering::AcqRel,Ordering::Acquire).is_ok(), "Workflow busy");
    let _session=Session;
    crate::notch::wake();
    let path=buadive_core::AppConfig::config_path().with_file_name("workflow-v1.json");
    let uia=UiaEngine::start()?;
    for _ in 0..40 {
        sleep(Duration::from_millis(100)).await;
        guard(d,epoch)?;
    }
    MODE.store(if record {1}else{2},Ordering::Release);
    let initial=view(d,&uia,epoch,None).await?;
    let id=Some(initial.window.hwnd);
    if record {
        let mut flow=Workflow {version:1,process:initial.window.process_name.clone(),
            class:initial.window.class_name.clone(),steps:vec![]};
        let mut prev=controls(&initial);
        let end=tokio::time::Instant::now()+Duration::from_secs(15);
        while tokio::time::Instant::now()<end {
            sleep(Duration::from_millis(250)).await;
            let next=controls(&view(d,&uia,epoch,id).await?);
            flow.steps.extend(changes(&prev,&next)?);
            ensure!(flow.steps.len()<=32,"Too many changes");
            prev=next;
        }
        ensure!(!flow.steps.is_empty(),"No supported control changes detected");
        guard(d,epoch)?;
        std::fs::create_dir_all(path.parent().context("Missing profile folder")?)?;
        let temporary=path.with_extension("pending");
        std::fs::write(&temporary,serde_json::to_vec_pretty(&flow)?)?;
        std::fs::rename(temporary,path)?;
        return Ok(format!("Saved {} control changes locally",flow.steps.len()));
    }
    ensure!(std::fs::metadata(&path).context("Record a workflow first")?.len()<65536);
    let flow:Workflow=serde_json::from_slice(&std::fs::read(path)?)?;
    ensure!(flow.version==1 && (1..=32).contains(&flow.steps.len()));
    ensure!(flow.process==initial.window.process_name && flow.class==initial.window.class_name,
        "This workflow belongs to a different app");
    for step in &flow.steps {
        let description = match step.after {
            State::Checked(goal) => format!("Turn {} {}",step.target.name,if goal {"on"}else{"off"}),
            State::Selected(true) => format!("Select {}", step.target.name),
            State::Selected(false) => anyhow::bail!("Invalid selection"),
        };
        let resolve=|s:&UiSnapshot| -> Result<(String,State)> {
            ensure!(s.window.process_name==flow.process && s.window.class_name==flow.class);
            controls(s).remove(&step.target).flatten().context("Control missing or ambiguous")
        };
        let prior=view(d,&uia,epoch,id).await?;
        let (_,state)=resolve(&prior)?;
        if state==step.after {continue}
        ensure!(std::mem::discriminant(&state)==std::mem::discriminant(&step.after));
        let req=ConfirmRequest { action:description,
            target:prior.window.title.clone(), detail:format!("Replay a local workflow in {}",flow.process) };
        let approval=tokio::task::spawn_blocking(move || crate::confirm::request_human_confirmation(&req)).await?;
        ensure!(approval==ConfirmOutcome::Approved,"Replay cancelled");
        let current=view(d,&uia,epoch,id).await?;
        let (fresh,now)=resolve(&current)?;
        ensure!(current.window.title==prior.window.title && now==state,"Target changed during approval");
        guard(d,epoch)?;
        let outcome=match step.after {
            State::Checked(_) => uia.toggle(&fresh).await?,
            State::Selected(_) => uia.select(&fresh).await?,
        };
        ensure!(outcome.used_pattern,"Native control unavailable");
        let mut verified=false;
        for _ in 0..8 {
            sleep(Duration::from_millis(120)).await;
            if resolve(&view(d,&uia,epoch,id).await?)?.1==step.after {verified=true;break}
        }
        ensure!(verified,"Change could not be verified");
    }
    Ok(format!("Verified {} workflow steps",flow.steps.len()))
}

#[test]
fn workflow_deltas() {
    let selector=|v:&str|Selector{role:"checkbox".into(),name:v.into(),automation:v.into()};
    let mut a=Controls::new();
    a.insert(selector("A"),Some(("e1".into(), State::Checked(false))));
    let mut b=a.clone();
    b.insert(selector("A"),Some(("e7".into(), State::Checked(true))));
    let steps=changes(&a,&b).unwrap();
    assert_eq!(steps.len(),1);
    assert!(!serde_json::to_string(&steps).unwrap().contains("e7"));
    a.insert(selector("B"),Some(("e2".into(),State::Checked(false))));
    b.insert(selector("B"),Some(("e8".into(),State::Checked(true))));
    assert!(changes(&a,&b).is_err());
    a.insert(selector("B"),None);
    assert_eq!(changes(&a,&b).unwrap().len(),1);
    let mut from=Controls::new();
    let mut to=Controls::new();
    for (title, prior) in [("first",true),("second",false)] {
        from.insert(selector(title),Some((title.into(),State::Selected(prior))));
        to.insert(selector(title),Some((title.into(),State::Selected(!prior))));
    }
    let selected=changes(&from,&to).unwrap();
    assert_eq!(selected.len(),1);
    assert_eq!(selected[0].target.name,"second");
}

/// Hosted integration fixture. Only ever target the window created by this child.
#[cfg(windows)]
#[test]
fn workflow_windows_control() -> Result<()> {
    use std::{io::{BufRead, BufReader}, process::{Command, Stdio}};
    struct Fixture(std::process::Child);
    impl Drop for Fixture {
        fn drop(&mut self) { let _=self.0.kill(); let _=self.0.wait(); }
    }
    let script=r#"
        Add-Type -AssemblyName System.Windows.Forms
        $f=New-Object Windows.Forms.Form
        $f.Text='Glide isolated workflow fixture'
        $b=New-Object Windows.Forms.CheckBox
        $b.Name='showTotals'
        $b.Text='Show totals'
        $b.AccessibleName='Show totals'
        $f.Controls.Add($b)
        $f.Show()
        [Console]::WriteLine($f.Handle.ToInt64())
        [Windows.Forms.Application]::Run($f)
    "#;
    let mut child=Fixture(Command::new("powershell.exe")
        .args(["-NoProfile","-NonInteractive","-STA","-Command",script])
        .stdout(Stdio::piped()).spawn()?);
    let mut line=String::new();
    BufReader::new(child.0.stdout.take().unwrap()).read_line(&mut line)?;
    let handle=line.trim().parse::<isize>()?;
    ensure!(handle!=0);
    tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(async {
        let uia=UiaEngine::start()?;
        let snap=uia.snapshot_window(handle,100).await?;
        ensure!(snap.window.title=="Glide isolated workflow fixture");
        let a=controls(&snap);
        let (key,(id,state))=a.iter().find_map(|(k,v)| {
            if k.name=="Show totals" {v.as_ref().map(|item|(k,item))} else {None}
        }).context("Synthetic checkbox missing")?;
        ensure!(*state==State::Checked(false));
        ensure!(uia.toggle(id).await?.used_pattern);
        sleep(Duration::from_millis(300)).await;
        let b=controls(&uia.snapshot_window(handle,100).await?);
        let steps=changes(&a,&b)?;
        ensure!(steps.len()==1 && steps[0].target==*key && steps[0].after==State::Checked(true));
        let fresh=b.get(key).unwrap().as_ref().unwrap();
        ensure!(uia.toggle(&fresh.0).await?.used_pattern);
        sleep(Duration::from_millis(300)).await;
        let c=controls(&uia.snapshot_window(handle,100).await?);
        ensure!(c.get(key).unwrap().as_ref().unwrap().1==State::Checked(false));
        Ok(())
    })
}
