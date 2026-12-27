#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod player;
#[cfg(debug_assertions)]
mod smoke;
use player::Player;
use slint::winit_030::{
    winit::event::{ElementState, WindowEvent},
    EventResult, WinitWindowAccessor,
};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, Instant},
};
slint::slint! {export { Main } from "../ui/main.slint";}

fn clock(t: f64) -> String {
    let s = t.max(0.) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
fn resume(pos: f64, len: f64) -> f64 {
    if pos > 2. && pos + 3. < len {
        pos
    } else {
        0.
    }
}
fn name(path: &str) -> SharedString {
    Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .as_ref()
        .into()
}
fn label(hw: &str) -> String {
    match hw {
        "" => "检测中".into(),
        "no" => "软解".into(),
        s => format!("硬解 · {}", s.trim_end_matches("-copy")),
    }
}
#[derive(Default)]
struct FrameRate(std::collections::VecDeque<Instant>);
impl FrameRate {
    fn sample(&mut self, now: Instant, paused: bool) -> usize {
        if paused {
            self.0.clear();
        }
        while self
            .0
            .front()
            .is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(1))
        {
            self.0.pop_front();
        }
        self.0.len()
    }
}
struct App {
    fps: FrameRate,
    p: Player,
    files: Vec<String>,
    index: Option<usize>,
    loaded: bool,
    mode: String,
    last_hw: String,
    wake: Instant,
    notice: Instant,
    poll: Instant,
    save: Instant,
    history: serde_json::Value,
    db: PathBuf,
    size: (i32, i32),
    crop: bool,
    tone: bool,
    tone_checked: bool,
}
impl App {
    fn new(p: Player) -> Self {
        let db = directories::ProjectDirs::from("org", "Luma", "LumaPlayer")
            .unwrap()
            .data_local_dir()
            .join("history.json");
        let history = std::fs::read(&db)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .filter(|v: &serde_json::Value| v.is_object())
            .unwrap_or(serde_json::json!({}));
        let now = Instant::now();
        Self {
            p,
            db,
            history,
            files: vec![],
            index: None,
            loaded: false,
            mode: "auto".into(),
            last_hw: String::new(),
            wake: now,
            notice: now,
            poll: now,
            save: now,
            size: (0, 0),
            fps: FrameRate::default(),
            crop: false,
            tone: false,
            tone_checked: false,
        }
    }
    fn remember(&mut self) {
        if !self.loaded {
            return;
        }
        if let Some(i) = self.index {
            let len = self.p.num("duration");
            if len <= 0. {
                return;
            }
            self.history[&self.files[i]] = resume(self.p.num("time-pos"), len).into();
            if let Err(e) = std::fs::create_dir_all(self.db.parent().unwrap())
                .and_then(|_| std::fs::write(&self.db, self.history.to_string()))
            {
                eprintln!("{e}")
            }
            self.save = Instant::now();
        }
    }
    fn tell(&mut self, u: &Main, msg: &str) {
        u.set_notice(msg.into());
        self.notice = Instant::now();
    }
    fn run(&mut self, u: &Main, args: &[&str]) {
        if let Err(e) = self.p.cmd(args) {
            self.tell(u, &e)
        }
    }
    fn add(&mut self, u: &Main, paths: Vec<PathBuf>) {
        let i = self.files.len();
        for path in paths {
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if ["srt", "ass", "ssa", "vtt", "sub"].contains(&ext.as_str()) {
                self.run(u, &["sub-add", &path.to_string_lossy(), "select"]);
                continue;
            }
            if ![
                "mp4", "mkv", "avi", "mov", "webm", "flv", "m4v", "ts", "m2ts", "mpg", "mpeg",
                "wmv", "ogv", "vob", "mts", "3gp", "mxf", "hevc", "h264", "h265", "y4m",
            ]
            .contains(&ext.as_str())
            {
                self.tell(u, "请选择本地视频或字幕文件");
                continue;
            }
            self.files.push(path.to_string_lossy().into_owned());
        }
        let labels: Vec<_> = self.files.iter().map(|s| name(s)).collect();
        u.set_files(ModelRc::from(labels.as_slice()));
        if self.files.len() > i {
            self.play(u, i)
        }
    }
    fn play(&mut self, u: &Main, i: usize) {
        if i >= self.files.len() {
            return;
        }
        self.remember();
        if self.tone {
            self.run(u, &["vf", "remove", "@hdr"]);
            self.tone = false;
        }
        self.loaded = false;
        self.fps.0.clear();
        u.set_fps(0);
        self.tone_checked = false;
        self.last_hw.clear();
        self.index = Some(i);
        self.size = (0, 0);
        let path = self.files[i].clone();
        u.set_file(name(&path));
        u.set_current(i as i32);
        u.set_frame(Default::default());
        u.set_notice("".into());
        self.run(u, &["loadfile", &path, "replace"]);
        self.run(u, &["set", "pause", "no"]);
    }
    fn adjust(&mut self, u: &Main, key: &str, v: f32) {
        match key {
            "seek" => self.run(u, &["seek", &v.to_string(), "absolute-percent+exact"]),
            "volume" => {
                self.run(u, &["set", "mute", "no"]);
                self.run(u, &["set", "volume", &v.to_string()])
            }
            _ => {
                let prop = [
                    "audio-delay",
                    "sub-delay",
                    "brightness",
                    "contrast",
                    "saturation",
                    "hue",
                ][v as usize];
                let by = if v < 2. { 0.1 } else { 5.0 } * if key == "plus" { 1. } else { -1. };
                self.run(u, &["add", prop, &by.to_string()]);
                self.tell(u, &format!("{}  {}", prop, self.p.get(prop)))
            }
        }
    }
    fn action(&mut self, u: &Main, k: &str) {
        self.wake = Instant::now();
        u.set_hidden(false);
        let i = self.index.unwrap_or(0);
        match k {
            "wake" => (),
            "debug" => {
                u.set_debug_mode(!u.get_debug_mode());
                self.fps.0.clear();
                u.set_fps(0);
            }
            "list" | "settings" | "close" => {
                let panel = match k {
                    "list" => 1,
                    "settings" => 2,
                    _ => 0,
                };
                u.set_panel(if u.get_panel() == panel { 0 } else { panel })
            }
            "open" => {
                if let Some(paths) = rfd::FileDialog::new().pick_files() {
                    self.add(u, paths)
                }
            }
            "sub" => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("字幕", &["ass", "srt", "ssa", "vtt", "sub"])
                    .pick_file()
                {
                    self.run(u, &["sub-add", &path.to_string_lossy(), "select"])
                }
            }
            "full" => {
                let full = !u.get_full();
                u.window().set_fullscreen(full);
                u.set_full(full);
                u.set_panel(0)
            }
            "esc" => {
                if u.get_panel() != 0 {
                    u.set_panel(0)
                } else if u.get_full() {
                    self.action(u, "full")
                }
            }
            "prev" => self.play(u, i.saturating_sub(1)),
            "next" => self.play(u, i + 1),
            "pause" if !self.loaded => self.action(u, "open"),
            "pause" if self.p.get("eof-reached") == "yes" => self.play(u, i),
            "pause" | "mute" | "sid" | "aid" => self.run(u, &["cycle", k]),
            "auto" | "soft" | "hard" => {
                let hw = if k == "soft" { "no" } else { "auto-copy" };
                // Without timestamps and an index mpv cannot restore the frame on decoder reinit.
                if self.loaded
                    && self.p.get("hwdec") != hw
                    && (self.p.get("seekable") != "yes"
                        || matches!(self.p.get("file-format").as_str(), "h264" | "hevc")
                        || self.p.num("duration") <= 0.)
                {
                    self.tell(
                        u,
                        "此视频无法定位，切换可能丢失进度。请在打开文件前选择解码方式。",
                    );
                    return;
                }

                if let Err(e) = self.p.cmd(&["set", "hwdec", hw]) {
                    self.tell(u, &e);
                    return;
                }
                self.mode = k.into();
                self.last_hw.clear();
            }
            "back" | "forward" => self.run(
                u,
                &[
                    "seek",
                    if k == "back" { "-5" } else { "5" },
                    "relative+exact",
                ],
            ),
            "up" | "down" => self.run(u, &["add", "volume", if k == "up" { "5" } else { "-5" }]),
            "step" => self.run(u, &["frame-step"]),
            "speed" => self.run(
                u,
                &[
                    "cycle-values",
                    "speed",
                    "1",
                    "1.25",
                    "1.5",
                    "1.75",
                    "2",
                    "0.5",
                    "0.75",
                ],
            ),
            "rotate" => self.run(
                u,
                &["cycle-values", "video-rotate", "0", "90", "180", "270"],
            ),
            "crop" => {
                let res = if self.crop {
                    self.p.cmd(&["vf", "remove", "@luma"])
                } else {
                    self.p
                        .cmd(&["vf", "add", "@luma:lavfi=[crop=iw:trunc(ih*0.8/2)*2]"])
                };
                match res {
                    Ok(_) => self.crop = !self.crop,
                    Err(e) => self.tell(u, &e),
                }
            }
            "reset" => {
                for prop in [
                    "audio-delay",
                    "sub-delay",
                    "brightness",
                    "contrast",
                    "saturation",
                    "hue",
                    "video-rotate",
                ] {
                    self.run(u, &["set", prop, "0"])
                }
                if self.crop {
                    self.action(u, "crop")
                }
            }
            "shot" => {
                if let Some(path) = rfd::FileDialog::new().set_file_name("Luma.png").save_file() {
                    match self
                        .p
                        .cmd(&["screenshot-to-file", &path.to_string_lossy(), "subtitles"])
                    {
                        Ok(_) => self.tell(u, "已保存截图"),
                        Err(e) => self.tell(u, &e),
                    }
                }
            }
            _ => (),
        }
    }
}
impl App {
    fn tick(&mut self, u: &Main) {
        if self.notice.elapsed().as_secs() >= 4 && !u.get_notice().is_empty() {
            u.set_notice("".into())
        }
        u.set_hidden(
            u.get_full()
                && u.get_panel() == 0
                && self.wake.elapsed().as_secs() >= 3
                && !u.get_paused(),
        );
        loop {
            let (id, reason) = self.p.event();
            match id {
                0 => break,
                8 => {
                    self.loaded = true;
                    if let Some(i) = self.index {
                        let t = self.history[&self.files[i]].as_f64().unwrap_or_default();
                        if t > 0. {
                            self.run(u, &["seek", &t.to_string(), "absolute+exact"])
                        }
                    }
                }
                7 if reason == 4 => {
                    self.loaded = false;
                    self.fps.0.clear();
                    u.set_fps(0);
                    self.tone_checked = false;
                    self.tell(u, "无法播放，请检查文件或编码格式")
                }
                _ => (),
            }
        }
        if !self.loaded {
            return;
        }
        let scale = u.window().scale_factor();
        let w = (u.get_video_width() * scale).round() as i32;
        let h = (u.get_video_height() * scale).round() as i32;
        if w > 0 && h > 0 {
            let size = (w, h);
            match self.p.frame(size.0, h, self.size != size) {
                Ok(Some(img)) => {
                    u.set_frame(img);
                    if u.get_debug_mode() && self.size == size {
                        self.fps.0.push_back(Instant::now());
                    }
                    self.size = size
                }
                Err(e) => self.tell(u, &e),
                _ => (),
            }
        }
        if self.poll.elapsed().as_millis() < 180 {
            return;
        }
        self.poll = Instant::now();
        let pos = self.p.num("time-pos");
        let len = self.p.num("duration");
        u.set_clock(clock(pos).into());
        u.set_total(clock(len).into());
        u.set_position(if len > 0. {
            (pos * 100. / len) as f32
        } else {
            0.
        });
        u.set_paused(self.p.get("pause") == "yes");
        if u.get_debug_mode() {
            u.set_fps(self.fps.sample(Instant::now(), u.get_paused()) as i32);
        }
        u.set_volume(if self.p.get("mute") == "yes" {
            0.
        } else {
            self.p.num("volume") as f32
        });
        u.set_speed(format!("{} 倍", self.p.num("speed")).into());
        if !self.tone_checked {
            self.tone_map(u);
        }
        let hw = self.p.get("hwdec-current");
        if hw != self.last_hw {
            if hw == "no" && self.mode == "hard" {
                self.tell(u, "硬解不可用，已切换至软解")
            }
            self.last_hw = hw.clone();
        }
        u.set_decoder(label(&hw).into());
        if u.get_panel() == 2 {
            let mode = match self.mode.as_str() {
                "soft" => "软解",
                "hard" => "硬解",
                _ => "自动",
            };
            u.set_info(
                format!(
                    "{}   {} × {}   {:.2} fps\n偏好 {}   当前 {}\n丢帧 {}   ·   {}",
                    self.p.get("video-format"),
                    self.p.get("width"),
                    self.p.get("height"),
                    self.p.num("container-fps"),
                    mode,
                    label(&hw),
                    self.p.get("frame-drop-count"),
                    if self.tone { "HDR → SDR" } else { "SDR" }
                )
                .into(),
            );
            u.set_tracks(
                format!(
                    "音轨 {}   ·   字幕 {}\n音频 {:+.1}s  字幕 {:+.1}s",
                    self.p.get("aid"),
                    self.p.get("sid"),
                    self.p.num("audio-delay"),
                    self.p.num("sub-delay")
                )
                .into(),
            );
        }
        if self.save.elapsed().as_secs() > 5 {
            self.remember()
        }
        if self.p.get("eof-reached") == "yes" {
            if let Some(i) = self.index {
                if i + 1 < self.files.len() {
                    self.play(u, i + 1)
                }
            }
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let u = Main::new()?;
    let p = match Player::new() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            rfd::MessageDialog::new()
                .set_title("Luma")
                .set_description(&e)
                .show();
            return Err(e.into());
        }
    };
    p.cmd(&["set", "volume", "80"])?;
    let app = Rc::new(RefCell::new(App::new(p)));
    let a = app.clone();
    let weak = u.as_weak();
    u.on_action(move |k| {
        if let Some(u) = weak.upgrade() {
            if let Ok(mut a) = a.try_borrow_mut() {
                a.action(&u, k.as_str())
            }
        }
    });
    let a = app.clone();
    let weak = u.as_weak();
    u.on_adjust(move |key, v| {
        if let Some(u) = weak.upgrade() {
            a.borrow_mut().adjust(&u, key.as_str(), v)
        }
    });
    let a = app.clone();
    let weak = u.as_weak();
    u.on_select(move |i| {
        if let Some(u) = weak.upgrade() {
            a.borrow_mut().play(&u, i as usize)
        }
    });
    let a = app.clone();
    let weak = u.as_weak();
    let ctrl = std::cell::Cell::new(false);
    u.window().on_winit_window_event(move |_, e| {
        use slint::winit_030::winit::keyboard::KeyCode::*;
        if let Some(u) = weak.upgrade() {
            match e {
                WindowEvent::DroppedFile(path) => {
                    if let Ok(mut a) = a.try_borrow_mut() {
                        a.add(&u, vec![path.clone()])
                    }
                }
                WindowEvent::ModifiersChanged(m) => {
                    ctrl.set(m.state().control_key() || m.state().super_key())
                }
                WindowEvent::KeyboardInput { event, .. }
                    if event.state == ElementState::Pressed =>
                {
                    if let slint::winit_030::winit::keyboard::PhysicalKey::Code(code) =
                        event.physical_key
                    {
                        let key = match code {
                            Space => "pause",
                            KeyO if ctrl.get() => "open",
                            KeyF | F11 => "full",
                            Escape => "esc",
                            ArrowRight => "forward",
                            ArrowLeft => "back",
                            ArrowUp => "up",
                            ArrowDown => "down",
                            KeyM => "mute",
                            KeyS => "shot",
                            Period => "step",
                            KeyL => "list",
                            F3 if !event.repeat => "debug",
                            _ => "",
                        };
                        if !key.is_empty() {
                            u.invoke_action(key.into());
                            return EventResult::PreventDefault;
                        }
                    }
                }
                _ => (),
            }
        }
        EventResult::Propagate
    });
    let timer = Timer::default();
    let weak = u.as_weak();
    let a = app.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(15), move || {
        if let Some(u) = weak.upgrade() {
            if let Ok(mut a) = a.try_borrow_mut() {
                a.tick(&u)
            }
        }
    });
    app.borrow_mut()
        .add(&u, std::env::args_os().skip(1).map(PathBuf::from).collect());
    #[cfg(debug_assertions)]
    if std::env::var_os("LUMA_SMOKE_TEST").is_some() {
        smoke::start(&u, app.clone());
    }
    u.run()?;
    app.borrow_mut().remember();
    Ok(())
}

#[cfg(test)]
mod tests;
const TONE_MAP:&str="@hdr:lavfi=[zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=mobius:desat=2,zscale=t=bt709:m=bt709:r=tv,format=yuv420p]";
impl App {
    fn tone_map(&mut self, u: &Main) {
        let transfer = self.p.get("video-dec-params/gamma");
        self.tone_checked = !transfer.is_empty();
        if matches!(transfer.as_str(), "pq" | "hlg" | "st2084" | "arib-std-b67") {
            match self.p.cmd(&["vf", "add", TONE_MAP]) {
                Ok(()) => self.tone = true,
                Err(_) => self.tell(u, "此运行库缺少 HDR 转换滤镜，颜色可能不准确"),
            }
        }
    }
}
