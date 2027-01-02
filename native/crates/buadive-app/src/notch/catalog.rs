//! Display and hit testing share the same logical rectangles.
use super::*;

const TABS: [(usize,&str,f32,f32);3] = [
    (LOCAL,"Recommended",12.,141.),
    (ALL_MODELS,"All models",155.,99.),
    (INSTALLED_MODELS,"Installed",256.,92.),
];
const ADVANCED: usize = 12;
const BROWSE: usize = 13;
const TAB: usize = 100;
const NONE: usize = usize::MAX;

pub(in crate::notch) fn height(page: usize) -> f32 {
    match page { LOCAL => 312., _ => 466. }
}

fn models(page: usize) -> Vec<usize> {
    (0..6).filter(|&i| page != INSTALLED_MODELS || is_installed(MODELS[i].0)).collect()
}

fn pick() -> Option<usize> {
    (*MEMORY.lock()).and_then(|(ram,gpu)| suggestion(ram,gpu))
}

pub(in crate::notch) fn hit(page: usize, x:f32, y:f32) -> usize {
    if (8.0..44.).contains(&y) {
        for (id,_,left,width) in TABS {
            if (left..left+width).contains(&x) { return TAB + id; }
        }
    }
    if !(12.0..348.).contains(&x) { return NONE; }
    let bottom = height(page);
    if (bottom-45.0..bottom-5.).contains(&y) { return ADVANCED; }
    if page == LOCAL {
        if (166.0..208.).contains(&y) && (26.0..334.).contains(&x) {
            return pick().unwrap_or(BROWSE);
        }
    } else if (54.0..366.).contains(&y) {
        let i = ((y-54.) / 52.) as usize;
        let list = models(page);
        if list.is_empty() && i == 1 { return BROWSE; }
        if (y-54.) % 52. < 50. { return list.get(i).copied().unwrap_or(NONE); }
    }
    NONE
}

pub(in crate::notch) fn click(page: usize,x:f32,y:f32,st:&NotchWindowState) -> (bool,bool) {
    let action = hit(page,x,y);
    if action == NONE { return (true,false); }
    HOVER_IDX.store(NONE, Ordering::Release);
    if action >= TAB {
        PAGE.store(action-TAB,Ordering::Release);
        if action-TAB == INSTALLED_MODELS { local(st,None); }
    } else if action == BROWSE {
        PAGE.store(ALL_MODELS,Ordering::Release);
    } else {
        CATALOG_PARENT.store(page,Ordering::Release);
        if action == ADVANCED { PAGE.store(RUNTIME,Ordering::Release); }
        else {
            SELECTED.store(action,Ordering::Release);
            PAGE.store(PACKAGE,Ordering::Release);
        }
    }
    (true,false)
}

fn name(i: usize) -> String {
    format!("Qwen3-VL {}B", [2,4,8][i%3])
}

fn size(i:usize) -> &'static str { MODELS[i].1.split('·').next_back().unwrap_or("").trim() }

pub(in crate::notch) fn paint(c:&mut Pixmap,scale:f32,page:usize,cfg:&AppConfig) -> Option<()> {
    let tr = Transform::from_scale(scale,scale);
    let top = PANEL_TOP + HEADER_H;
    let hover = HOVER_IDX.load(Ordering::Acquire);
    let primary = (246,249,255);
    let muted = (195,204,209);
    let accent = (139,210,255);
    let reg = inter(false)?;
    let bold = inter(true).unwrap_or(reg);
    let text = |c:&mut Pixmap,s:&str,x:f32,y:f32,px:f32,strong:bool,color,limit:f32| {
        let face = if strong { bold } else { reg };
        let fit = truncate_head(s,face,px*scale,limit*scale);
        draw_text(c,face,&fit,px*scale,(x*scale).round() as i32,((top+y)*scale).round() as i32,color);
    };
    let fill = |c:&mut Pixmap,x,y:f32,w,h,rgba| paint_pill(c,tr,x,top+y,w,h,rgba);
    fill(c,12.,8.,336.,36.,(7,18,38,240));
    for (id,label,x,w) in TABS {
        if page == id || hover == TAB+id {
            fill(c,x,8.,w,36.,if page==id {(43,81,144,255)} else {(29,54,92,255)});
        }
        let width = buadive_cursor::typography::measure_text(label,13.*scale,Some(bold))/scale;
        text(c,label,x+(w-width)/2.,31.,13.,true,if page==id {primary} else {muted},w);
    }
    if page == LOCAL {
        let memory = *MEMORY.lock();
        let rec = memory.and_then(|(free,gpu)| suggestion(free,gpu));
        let info = match memory {
            Some((ram,gpu)) if gpu >= 1024 => format!("{:.1} GB free RAM   ·   {:.1} GB VRAM",ram as f32/1024.,gpu as f32/1024.),
            Some((ram,_)) => format!("{:.1} GB free RAM   ·   Shared graphics",ram as f32/1024.),
            None => "Memory estimate unavailable".to_owned(),
        };
        fill(c,12.,56.,336.,166.,(25,50,90,255));
        text(c,&info,26.,81.,13.,true,accent,308.);
        let (title,reason,button) = if let Some(i) = rec {
            (name(i),format!("{}  ·  Q4  ·  Text and screen images",size(i)),if is_installed(MODELS[i].0) {"Manage model"} else {"View download"})
        } else if memory.is_some() {
            ("Keep memory free".into(),"Local models may be slow. Use a connected AI.".into(),"Browse all models")
        } else {
            ("Choose a model".into(),"Compare memory and download sizes.".into(),"Browse all models")
        };
        text(c,&title,26.,117.,22.,true,primary,308.);
        text(c,&reason,26.,143.,13.,false,muted,308.);
        fill(c,26.,166.,308.,42.,if hover==rec.unwrap_or(BROWSE) {(55,114,249,255)} else {(38,90,220,255)});
        text(c,button,42.,192.,14.,true,primary,263.);
        text(c,"›",309.,193.,20.,true,primary,18.);
    } else {
        let list = models(page);
        if list.is_empty() {
            text(c,"No models detected",19.,84.,16.,true,primary,320.);
            fill(c,12.,106.,336.,48.,(28,57,100,255));
            text(c,"Browse all models",25.,135.,14.,true,accent,300.);
        }
        for (row,i) in list.into_iter().enumerate() {
            let y = 54.+row as f32*52.;
            let tag = MODELS[i].0;
            let active = cfg.provider == ProviderKind::OpenAiByok && cfg.api().openai_base_url == LOCAL_URL && cfg.model == tag;
            let hint = if active {"Active"} else if is_installed(tag) {"Installed"} else if Some(i)==pick() {"Suggested"} else {size(i)};
            if hover==i || active { fill(c,12.,y,336.,50.,(31,59,102,255)); }
            text(c,&name(i),21.,y+21.,14.5,true,primary,194.);
            text(c,if i<3 {"Q4_K_M  ·  Smaller download"} else {"Q8_0  ·  Higher precision"},21.,y+41.,12.5,false,muted,202.);
            text(c,hint,237.,y+30.,13.,true,accent,86.);
            text(c,"›",326.,y+31.,17.,true,muted,16.);
        }
    }
    let bottom = height(page);
    let status = LOCAL_STATUS.lock().clone();
    let hint = if !status.is_empty() { status.as_str() }
        else if page == LOCAL { "Estimate only. You can choose any model." }
        else { "All downloads include vision support." };
    text(c,hint,17.,bottom-62.,13.,false,muted,326.);
    if hover == ADVANCED { fill(c,12.,bottom-45.,336.,40.,(28,54,91,255)); }
    text(c,"Advanced settings",18.,bottom-20.,13.5,true,accent,280.);
    text(c,"›",326.,bottom-19.,17.,true,muted,16.);
    Some(())
}

#[test]
fn local_recommendation_tabs_and_row_bounds() {
    assert_eq!(hit(LOCAL,170.,20.),TAB+ALL_MODELS);
    assert_eq!(hit(LOCAL,317.,20.),TAB+INSTALLED_MODELS);
    assert_eq!(hit(LOCAL,18.,288.),ADVANCED);
    assert_eq!(hit(ALL_MODELS,25.,105.),NONE);
    for i in 0..6 {
        assert_eq!(hit(ALL_MODELS,60.,72.+52.*i as f32),i);
    }
}
