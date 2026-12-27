use super::*;
pub fn start(u: &Main, app: Rc<RefCell<App>>) {
    let path = std::env::current_dir().unwrap().join("target/smoke.y4m");
    let mut data = b"YUV4MPEG2 W160 H90 F25:1 Ip A1:1 C420jpeg\n".to_vec();
    for i in 0..250 {
        data.extend_from_slice(b"FRAME\n");
        data.extend(vec![60 + (i % 120) as u8; 160 * 90]);
        data.extend(vec![128; 160 * 45]);
    }
    std::fs::write(&path, data).unwrap();
    app.borrow_mut().db = path.with_extension("json");
    app.borrow_mut().add(u, vec![path]);
    u.invoke_action("debug".into());
    for (ms, key) in [
        (2400, "settings"),
        (3200, "soft"),
        (4000, "hard"),
        (4800, "pause"),
        (5400, "debug"),
        (6000, "end"),
    ] {
        let weak = u.as_weak();
        let a = app.clone();
        Timer::single_shot(Duration::from_millis(ms), move || {
            let u = weak.unwrap();
            println!("debug={} fps={}", u.get_debug_mode(), u.get_fps());
            if key == "soft" || key == "settings" {
                if let Ok(rgb) = u.window().take_snapshot() {
                    let mut data =
                        format!("P6\n{} {}\n255\n", rgb.width(), rgb.height()).into_bytes();
                    data.extend_from_slice(rgb.as_bytes());
                    std::fs::write(format!("target/{key}.ppm"), data).unwrap();
                }
            }
            let p = &a.borrow().p;
            println!(
                "{key} {} {} {} {} {:?}",
                p.get("time-pos"),
                p.get("hwdec-current"),
                p.get("pause"),
                u.get_notice(),
                u.get_frame().size()
            );
            if key == "end" {
                slint::quit_event_loop().unwrap();
                return;
            }
            let w = u.as_weak();
            slint::invoke_from_event_loop(move || w.unwrap().invoke_action(key.into())).unwrap();
        });
    }
}
