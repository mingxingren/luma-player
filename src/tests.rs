use super::*;
#[test]
fn timeline() {
    assert_eq!(clock(3723.4), "1:02:03");
    assert_eq!(clock(-1.), "00:00");
    assert_eq!(resume(37., 120.), 37.);
    assert_eq!(resume(119., 120.), 0.);
}
#[test]
fn decoder_status() {
    assert_eq!(label("no"), "软解");
    assert_eq!(label(""), "检测中");
    assert_eq!(label("d3d11va-copy"), "硬解 · d3d11va");
}
#[test]
#[ignore = "requires libmpv"]
fn local_video() {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!("luma-{}.y4m", std::process::id()));
    let mut file = std::fs::File::create(&path).unwrap();
    file.write_all(b"YUV4MPEG2 W160 H90 F25:1 Ip A1:1 C420jpeg\n")
        .unwrap();
    for i in 0..150 {
        file.write_all(b"FRAME\n").unwrap();
        file.write_all(&vec![if i < 75 { 80 } else { 180 }; 160 * 90])
            .unwrap();
        file.write_all(&vec![128; 160 * 45]).unwrap();
    }
    drop(file);
    let p = Player::new().unwrap();
    p.cmd(&["set", "pause", "yes"]).unwrap();
    p.cmd(&["loadfile", path.to_str().unwrap()]).unwrap();
    fn wait_frame(p: &Player, lo: u8, hi: u8) {
        for _ in 0..300 {
            while p.event().0 != 0 {}
            if let Some(img) = p.frame(160, 90, false).unwrap() {
                let rgb = img.to_rgba8().unwrap();
                let val = rgb.as_bytes()[4 * (45 * 160 + 80)];
                if val >= lo && val <= hi {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!(
            "no expected frame at {} hwdec={} codec={}",
            p.get("time-pos"),
            p.get("hwdec-current"),
            p.get("video-format")
        );
    }
    wait_frame(&p, 50, 110);
    assert_eq!(p.get("hwdec-current"), "no");
    p.cmd(&["set", "hwdec", "no"]).unwrap();
    p.cmd(&["seek", "4", "absolute+exact"]).unwrap();
    wait_frame(&p, 150, 220);
    assert_eq!(p.get("pause"), "yes");
    p.cmd(&["set", "hwdec", "auto-copy"]).unwrap();
    let shot = path.with_extension("png");
    p.cmd(&["screenshot-to-file", shot.to_str().unwrap(), "subtitles"])
        .unwrap();
    assert!(shot.metadata().unwrap().len() > 50);
    drop(p);
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(shot);
}
#[test]
#[ignore = "requires libmpv and H264 sample"]
fn hardware() {
    let p = Player::new().unwrap();
    let path = std::env::var("LUMA_H264").unwrap();
    p.cmd(&["loadfile", &path]).unwrap();
    p.cmd(&["set", "pause", "yes"]).unwrap();
    let mut position = None;
    for mode in ["auto-copy", "no", "auto-copy"] {
        p.cmd(&["set", "hwdec", mode]).unwrap();
        for _ in 0..55 {
            while p.event().0 != 0 {}
            let _ = p.frame(320, 176, false).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        println!(
            "requested {mode} {} {} {} {}",
            p.get("video-format"),
            p.get("hwdec-current"),
            p.get("time-pos"),
            p.get("video-dec-params/gamma")
        );
        assert_eq!(p.get("video-format"), "h264");
        assert_eq!(p.get("pause"), "yes");
        let now = p.num("time-pos");
        if let Some(t) = position {
            assert!((now - t as f64).abs() < 0.1)
        } else {
            p.cmd(&["seek", "1.2", "absolute+exact"]).unwrap();
            position = Some(1.2);
        }
        if mode == "no" {
            assert_eq!(p.get("hwdec-current"), "no")
        } else {
            assert!(!matches!(p.get("hwdec-current").as_str(), "" | "no"))
        }
    }
}
#[test]
fn rolling_fps() {
    let mut fps = FrameRate::default();
    let start = Instant::now();
    for i in 0..=25 {
        fps.0.push_back(start + Duration::from_millis(i * 40));
    }
    let now = start + Duration::from_secs(1);
    assert_eq!(fps.sample(now, false), 25);
    assert_eq!(fps.sample(now + Duration::from_millis(400), false), 15);
    assert_eq!(fps.sample(now + Duration::from_millis(400), true), 0);
    assert_eq!(fps.sample(now + Duration::from_millis(410), false), 0);
}
