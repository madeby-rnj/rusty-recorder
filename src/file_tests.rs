use super::*;
use std::fs;
fn fixture(tag: &str) -> (PathBuf, App) {
    let root = std::env::current_dir()
        .unwrap()
        .join(".build")
        .join("bar074")
        .join(format!("{}-{}", tag, storage::stamp()));
    let mut a = App::default();
    a.prefs.folder = root.join("Dummy recordings");
    fs::create_dir_all(&a.prefs.folder).unwrap();
    let mut cache = cache::Cache::new(&a.prefs.folder, Preset::Hd30).unwrap();
    a.clip().set_preset(Preset::Hd30);
    let mut image = vec![0x231957; 1280 * 720];
    for row in image.chunks_mut(1280).skip(180).take(280) {
        row[320..620].fill(0xf0774d);
    }
    let pic = Arc::new(cache.store(&image).unwrap());
    a.clip().frames = cache.append(&pic, 0, 12, None).unwrap();
    (root, a)
}
fn completed(job: &mut FileJob) -> PathBuf {
    let start = Instant::now();
    while job.pending() {
        assert!(start.elapsed().as_secs() < 25);
        job.poll(false);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let FileJob::Finished(path, _) = job else {
        panic!("no completion")
    };
    path.clone().unwrap()
}
#[test]
fn export_follows_configured_folder() {
    let (root, mut a) = fixture("default");
    let other = root.join("Dummy exports");
    fs::create_dir(&other).unwrap();
    unsafe {
        a.action(0, 5212, 0, 0);
    }
    let path = completed(&mut a.export);
    assert_eq!(path.parent(), Some(a.prefs.folder.as_path()));
    assert!(other.read_dir().unwrap().next().is_none());
}
#[test]
fn file_errors_and_collisions_never_report_success() {
    let (root, mut a) = fixture("failure");
    let sentinel = root.join("Take-existing.mp4");
    fs::write(&sentinel, b"original").unwrap();
    assert!(storage::save_named(&root, &a.clip, "Take", "existing", &Progress::default()).is_err());
    assert_eq!(fs::read(&sentinel).unwrap(), b"original");
    for path in [root.join("missing"), sentinel.clone()] {
        a.prefs.export_folder = Some(path);
        unsafe {
            a.action(0, 5212, 0, 0);
        }
        assert!(matches!(&a.export, FileJob::Finished(Err(_), _)));
        assert!(a.export.label("Export").unwrap().contains("failed"));
    }
    let clip = (*a.clip).clone();
    a.saving.start(sentinel, clip, "Recording");
    while a.saving.pending() {
        a.saving.poll(false);
    }
    assert!(matches!(&a.saving, FileJob::Finished(Err(_), _)));
    let (tx, rx) = mpsc::channel();
    drop(tx);
    a.export = FileJob::Writing(Pending::new(rx, 1));
    a.export.poll(false);
    assert!(matches!(&a.export, FileJob::Finished(Err(_), _)));
}
#[link(name = "user32")]
extern "system" {
    fn CreateDesktopW(
        name: *const u16,
        device: usize,
        mode: usize,
        flags: u32,
        access: u32,
        attrs: usize,
    ) -> Handle;
    fn SetThreadDesktop(d: Handle) -> i32;
    fn CloseDesktop(d: Handle) -> i32;
    fn EnumThreadWindows(
        t: u32,
        cb: unsafe extern "system" fn(Handle, isize) -> i32,
        param: isize,
    ) -> i32;
    fn GetWindowTextW(h: Handle, text: *mut u16, size: i32) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}
unsafe extern "system" fn select(h: Handle, id: isize) -> i32 {
    let mut text = [0; 128];
    let n = GetWindowTextW(h, text.as_mut_ptr(), 128);
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == std::process::id()
        && String::from_utf16_lossy(&text[..n as usize]) == "Choose export folder"
    {
        PostMessageW(h, 273, id as usize, 0);
        return 0;
    }
    1
}
unsafe fn choose(folder: &PathBuf, button: isize) -> Option<PathBuf> {
    let t = GetCurrentThreadId();
    let (tx, rx) = mpsc::channel::<()>();
    let thread = std::thread::spawn(move || {
        for i in 0..25 {
            if rx
                .recv_timeout(std::time::Duration::from_millis(400))
                .is_ok()
            {
                break;
            }
            EnumThreadWindows(t, select, if i < 15 { button } else { 2 });
        }
    });
    let result = storage::pick(0, folder, "Choose export folder");
    let _ = tx.send(());
    thread.join().unwrap();
    result.unwrap()
}
#[test]
#[ignore]
fn local_native_export_selection() {
    let root = std::env::current_dir()
        .unwrap()
        .join(".build")
        .join("bar074");
    assert!(PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).starts_with(&root));
    unsafe {
        let desktop = CreateDesktopW(
            wide(&format!("RecorderQA-{}", storage::stamp())).as_ptr(),
            0,
            0,
            0,
            0x000f01ff,
            0,
        );
        assert_ne!(desktop, 0);
        let result = std::thread::spawn(move || {
            assert_ne!(SetThreadDesktop(desktop), 0);
            let (root, mut a) = fixture("picker");
            let other = root.join("Exports Ω two");
            fs::create_dir(&other).unwrap();
            a.prefs.save().unwrap();
            let recording = a.prefs.folder.clone();
            a.stop(0, "Stopped");
            assert!(matches!(&a.saving, FileJob::Idle));
            assert!(!recording.read_dir().unwrap().filter_map(Result::ok).any(|e| e.path().extension().and_then(|x| x.to_str()) == Some("mp4")));
            let picked = choose(&other, 1).unwrap();
            assert_eq!(picked, other);
            a.set_destination(Some(picked)).unwrap();
            assert_eq!(a.prefs.destination(), other);
            assert!(!a.export.pending());
            let cancel = choose(&recording, 2);
            assert_eq!(cancel, None);
            assert!(matches!(&a.export, FileJob::Idle));
            a.prefs = storage::Preferences::load().unwrap();
            assert_eq!(a.prefs.destination(), other);
            assert_eq!(a.prefs.folder, recording);
            for gif in [false, true] {
                a.options.gif = gif;
                a.action(0, 5212, 0, 0);
                assert_eq!(a.export.label("Export").unwrap(), "Exporting…");
                let output = completed(&mut a.export);
                assert_eq!(output.parent(), Some(other.as_path()));
                assert_eq!(output.extension().unwrap(), if gif { "gif" } else { "mp4" });
                assert!(output.metadata().unwrap().len() > 500);
                assert!(a
                    .export
                    .label("Export")
                    .unwrap()
                    .starts_with("Export saved"));
                println!("verified {}", output.display());
            }
            assert!(!recording.read_dir().unwrap().filter_map(Result::ok).any(|e| e.path().extension().and_then(|x| x.to_str()) == Some("mp4")));
            a.action(0, 5214, 0, 0);
            assert_eq!(
                storage::Preferences::load().unwrap().destination(),
                recording
            );
        })
        .join();
        CloseDesktop(desktop);
        result.unwrap();
    }
}

#[test]
fn interrupt_both_formats_and_recover_after_source_failure() {
    for gif in [false, true] {
        let (root, mut a) = fixture("interrupted");
        let mut cache = cache::Cache::new(&root, Preset::Hd30).unwrap();
        let pic = cache.store(&vec![0x883377; 1280 * 720]).unwrap();
        a.clip().frames = cache.append(&pic, 0, 600, None).unwrap();
        let out = root.join("output");
        fs::create_dir(&out).unwrap();
        a.prefs.export_folder = Some(out.clone());
        a.options.gif = gif;
        unsafe {
            a.action(0, 5212, 0, 0);
        }
        let start = Instant::now();
        loop {
            assert!(start.elapsed().as_secs() < 15);
            a.export.poll(false);
            let FileJob::Writing(p) = &a.export else {
                panic!("expected active encoder")
            };
            if p.percent > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        unsafe {
            a.action(0, 5216, 0, 0);
        }
        while a.export.pending() {
            assert!(start.elapsed().as_secs() < 20);
            a.export.poll(false);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(matches!(a.export, FileJob::Idle));
        assert_eq!(out.read_dir().unwrap().count(), 0);
        assert_eq!(a.clip.frames.pixels(598, false).unwrap().0[0], 0x883377);
    }
    let (_, mut a) = fixture("lost-source");
    let start = Instant::now();
    a.recording = Some(start);
    a.pending = Some(record(
        Source::window(0, std::process::id(), String::new()),
        start,
        Preset::Hd30,
        a.prefs.folder.clone(),
        false,
    ));
    while a.recording.is_some() {
        assert!(start.elapsed().as_secs() < 10);
        unsafe {
            a.tick(0);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(a.capture_error.as_ref().unwrap().contains("Window closed"));
    assert!(matches!(&a.saving, FileJob::Idle));
    assert!(!a.clip.frames.is_empty());
    unsafe { a.action(0, 5212, 0, 0); }
    assert!(completed(&mut a.export).is_file());
}
#[test]
fn late_zoom_and_view_only_changes() {
    let (root, mut a) = fixture("late");
    let mut cache = cache::Cache::new(&root, Preset::Hd30).unwrap();
    let pic = cache.store(&vec![0xff3377; 1280 * 720]).unwrap();
    a.clip().frames = cache.append(&pic, 12000, 2, None).unwrap();
    for i in 0..1800 {
        a.clip().add(i * 6, Some((200., 300.)), false, false);
    }
    unsafe {
        a.action(0, ZOOM_BASE + 3 * 1750, 0, 0);
    }
    assert_eq!(a.selected, 1750);
    let before = a.clip.render(10502).unwrap();
    a.adjust_view(5302, 0);
    a.begin_scroll(830);
    a.adjust_view(5303, 1000);
    assert!(a.clip.render(10502).unwrap() == before);
    a.adjust_view(5301, 0);
    assert!(a.clip.render(10502).unwrap() == before);
}
