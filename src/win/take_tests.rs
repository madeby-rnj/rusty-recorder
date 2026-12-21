use super::*;
use std::time::Duration;
#[link(name = "user32")]
extern "system" {
    fn CreateDesktopW(n: *const u16, d: usize, m: usize, f: u32, a: u32, b: usize) -> Handle;
    fn SetThreadDesktop(d: Handle) -> i32;
    fn CloseDesktop(d: Handle) -> i32;
    fn PeekMessageW(m: *mut Msg, h: Handle, a: u32, b: u32, c: u32) -> i32;
}
unsafe fn drag(a: &mut App) {
    let mut r = Rect::default();
    GetWindowRect(a.bar.root, &mut r);
    let mut m = Msg::default();
    m.hwnd = a.bar.grip;
    for (id, x) in [(0x201, 10i32), (0x200, -60), (0x202, 10)] {
        m.id = id;
        m.w = (id != 0x202) as usize;
        m.l = (10 << 16) | (x as u16 as isize);
        assert!(a.bar.movement(&m));
    }
    let mut end = Rect::default();
    GetWindowRect(a.bar.root, &mut end);
    assert_ne!(r.0, end.0);
    assert_eq!(a.source, 0);
}
#[test]
#[ignore]
fn isolated_take() {
    unsafe {
        let d = CreateDesktopW(wide(&storage::stamp()).as_ptr(), 0, 0, 0, 0xf01ff, 0);
        assert_ne!(d, 0);
        let outcome = std::thread::spawn(move || {
            assert_ne!(SetThreadDesktop(d), 0);
            let root = std::env::current_dir()
                .unwrap()
                .join(".build/rc75")
                .join(storage::stamp());
            let mut a = App::default();
            a.prefs.folder = root.join("raw");
            a.prefs.export_folder = Some(root.join("edited"));
            for p in [&a.prefs.folder, a.prefs.destination()] {
                std::fs::create_dir_all(p).unwrap();
            }
            let h = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("Dummy").as_ptr(),
                0x90000000,
                0,
                0,
                1280,
                720,
                0,
                0,
                GetModuleHandleW(0),
                0,
            );
            assert_ne!(h, 0);
            a.sources
                .push(Source::window(h, std::process::id(), "Dummy".into()));
            assert!(a.bar.show(h, a.sources.first(), false));
            drag(&mut a);
            a.clip().set_preset(Preset::Hd30);
            assert!(a.bar.show(h, a.sources.first(), true));
            let start = Instant::now();
            a.recording = Some(start);
            a.pending = Some(record(
                a.sources[0].clone(),
                start,
                Preset::Hd30,
                a.prefs.folder.clone(),
                true,
            ));
            let seconds = std::env::var("TAKE_SECONDS")
                .unwrap()
                .parse::<u64>()
                .unwrap();
            let mut n = 0;
            let mut m = Msg::default();
            while start.elapsed().as_secs() < seconds {
                while PeekMessageW(&mut m, 0, 0, 0, 1) != 0 {
                    DispatchMessageW(&m);
                }
                assert_eq!(a.drain(), None);
                if start.elapsed().as_millis() / 200 >= n {
                    SetWindowTextW(h, wide(&format!("Dummy {n:05}")).as_ptr());
                    if n == 9 {
                        drag(&mut a);
                        assert!(a.recording.is_some());
                    }
                    n += 1;
                }
                std::thread::sleep(Duration::from_millis(4));
            }
            println!(
                "stop {:?} ticks {} received {} fresh {} changed {} gpu {} {}",
                start.elapsed(),
                a.clip.frames.len(),
                a.received,
                a.samples,
                a.changes,
                a.gpu,
                root.display()
            );
            a.action(0, 4, 0, 0);
            assert!(a.recording.is_none());
            assert!(a.clip.frames.len().abs_diff(seconds as usize * 60) < 12);
            assert!(
                a.clip.frames.pixels(0, false).unwrap().0
                    != a.clip
                        .frames
                        .pixels(a.clip.frames.len() - 1, false)
                        .unwrap()
                        .0,
                "unchanged"
            );
            a.action(0, 5, 0, 0);
            std::thread::sleep(Duration::from_millis(120));
            assert!(a.advance_playback());
            a.playing = None;
            assert!(matches!(&a.saving, FileJob::Idle));
            assert!(!a.prefs.folder.read_dir().unwrap().filter_map(Result::ok).any(|e| e.path().extension().and_then(|x| x.to_str()) == Some("mp4")));
            a.action(0, 5212, 0, 0);
            a.action(0, 5212, 0, 0);
            let job = &mut a.export;
            while job.pending() {
                assert!(start.elapsed().as_secs() < seconds + 600);
                job.poll(false);
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(matches!(job, FileJob::Finished(Ok(_), _)));
            assert_eq!(a.prefs.destination().read_dir().unwrap().count(), 1);
            DestroyWindow(h);
        })
        .join();
        CloseDesktop(d);
        outcome.unwrap();
    }
}
