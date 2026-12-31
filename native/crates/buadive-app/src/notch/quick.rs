//! Attached native settings panel. Coordinates are logical pixels just like the bar.
use super::*;
use std::sync::atomic::AtomicUsize;
const ROOT: usize = 1;
const TOP: f32 = 50.;
const HEADER: f32 = 42.;
const ROW: f32 = 46.;
static PAGE: AtomicUsize = AtomicUsize::new(0);
const ITEMS: [(&str, &str, usize); 5] = [
    ("Your AI", "Choose a provider and model", 1),
    ("Voice and language", "Microphone and speech recognition", 2),
    ("Access and safety", "Permissions and excluded apps", 3),
    ("Connected accounts", "Manage providers and saved keys", 4),
    ("Keyboard shortcuts", "Change how you start a task", 3),
];

pub(super) fn close() { PAGE.store(0, Ordering::Release); }

pub(super) fn click(x:f32, y:f32, st:&NotchWindowState) -> bool {
    let page = PAGE.load(Ordering::Acquire);
    if y < TOP {
        if (IDLE_W as f32 - 82.0..IDLE_W as f32 - 44.0).contains(&x) {
            PAGE.store(if page == 0 { ROOT } else { 0 }, Ordering::Release);
            return true;
        }
        close();
        return false;
    }
    if y < TOP + HEADER {
        PAGE.store(if x < 70. && page > ROOT { ROOT } else { 0 }, Ordering::Release);
    } else if page == ROOT {
        let idx = ((y-TOP-HEADER)/ROW) as usize;
        if idx < ITEMS.len() { PAGE.store(idx+2, Ordering::Release); }
    } else if page > ROOT && y >= TOP + HEADER + ROW {
        let (_, _, route) = ITEMS[page-2];
        close();
        SETTINGS_REQUEST.store(route, Ordering::Release);
        st.shared.open_companion.store(true, Ordering::Release);
    }
    true
}

pub(super) fn attach(frame: Pixmap, scale:f32, cfg:&AppConfig) -> Pixmap {
    let page=PAGE.load(Ordering::Acquire);
    if page==0 { return frame; }
    paint(&frame,scale,cfg,page).unwrap_or(frame)
}

pub(super) fn paint(frame:&Pixmap, scale:f32, cfg:&AppConfig, page:usize) -> Option<Pixmap> {
    let regular=inter(false)?;
    let bold=inter(true).unwrap_or(regular);
    let rows=if page==ROOT { ITEMS.len() } else { 2 };
    let height=HEADER+ROW*rows as f32+7.;
    let mut canvas=Pixmap::new(frame.width(),((TOP+height)*scale).ceil() as u32)?;
    canvas.draw_pixmap(0,0,frame.as_ref(),&PixmapPaint::default(),Transform::identity(),None);
    let mut p=Paint::default();
    let tr=Transform::from_scale(scale,scale);
    let width=frame.width() as f32/scale;
    let shell=rounded_rect(0.8,TOP,width-1.6,height-1.,16.)?;
    p.set_color(Color::from_rgba8(17,34,62,247));
    canvas.fill_path(&shell,&p,FillRule::Winding,tr,None);
    p.set_color(Color::from_rgba8(114,168,242,108));
    canvas.stroke_path(&shell,&p,&Stroke{width:1.,..Default::default()},tr,None);
    let mut label=|value:&str,x:f32,y:f32,size:f32,strong:bool| {
        let face=if strong {bold} else {regular};
        let short=truncate_head(value,face,size*scale,(width-x-8.).max(18.)*scale);
        draw_text(&mut canvas,face,&short,size*scale,(x*scale) as i32,((TOP+y)*scale) as i32,
            if strong {(238,245,255)}else{(170,196,227)});
    };
    label(if page==ROOT {"Settings"} else {"‹  Back"},16.,27.,15.,true);
    label("×",width-31.,27.,17.,true);
    if page==ROOT {
        for (i,(title,note,_)) in ITEMS.iter().enumerate() {
            let y=HEADER+i as f32*ROW;
            label(title,16.,y+16.,13.,true);
            label(note,16.,y+32.,11.,false);
            label("›",width-30.,y+23.,16.,true);
        }
    } else {
        let (title,_,_)=ITEMS[page-2];
        let detail=match page-2 {
            0 => cfg.provider.display_name().to_string(),
            1 => buadive_core::SpeechModel::from_path(&cfg.voice.stt_model_path).label().into(),
            2 => format!("{} excluded applications",cfg.excluded_apps.len()),
            3 => format!("{} account profiles",cfg.accounts.len()),
            _ => cfg.hotkeys.toggle_notch.clone(),
        };
        label(title,16.,HEADER+16.,13.,true);
        label(&detail,16.,HEADER+32.,11.,false);
        label("Open full settings  ›",16.,HEADER+ROW+26.,13.,true);
    }
    Some(canvas)
}
