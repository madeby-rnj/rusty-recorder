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
        assert!(a.export.label().unwrap().contains("failed"));
    }
    let clip = (*a.clip).clone();
    a.export.start(sentinel, clip);
    while a.export.pending() {
        a.export.poll(false);
    }
    assert!(matches!(&a.export, FileJob::Finished(Err(_), _)));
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
            assert!(matches!(a.export, FileJob::Idle));
            assert!(!recording
                .read_dir()
                .unwrap()
                .flatten()
                .any(|e| e.path().extension().is_some_and(|v| v == "mp4")));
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
                assert_eq!(a.export.label().unwrap(), "Exporting…");
                let output = completed(&mut a.export);
                assert_eq!(output.parent(), Some(other.as_path()));
                assert_eq!(output.extension().unwrap(), if gif { "gif" } else { "mp4" });
                assert!(output.metadata().unwrap().len() > 500);
                assert!(a.export.label().unwrap().starts_with("Export saved"));
                println!("verified {}", output.display());
            }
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
        storage::Scratch::create(&a.prefs.folder, Preset::Hd30).unwrap(),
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
    assert!(matches!(a.export, FileJob::Idle));
    assert!(!a.clip.frames.is_empty());
    unsafe {
        a.action(0, 5212, 0, 0);
    }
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
    a.adjust_view(5304, studio::VIEW_LEFT + 50);
    a.begin_scroll(830);
    a.adjust_view(5303, 1000);
    assert!(a.clip.render(10502).unwrap() == before);
    a.adjust_view(5304, studio::VIEW_LEFT);
    assert!(a.clip.render(10502).unwrap() == before);
}

#[test]
fn blur_drag_preview() {
    for value in 0..=100 {
        assert_eq!(scene::blur_value(scene::blur_x(value)), value);
    }
    for preset in [Preset::Hd30, Preset::Full60] {
        let (root, mut a) = fixture("blur");
        a.clip().set_preset(preset);
        let (w, h) = preset.dims();
        let mut cache = cache::Cache::new(&root, preset).unwrap();
        let image = cache.store(&vec![0x231957; w * h]).unwrap();
        a.clip().frames = cache.append(&image, 0, 12, None).unwrap();
        a.clip().scene.pad = 18;
        a.preview = Some((0, a.clip.render(0).unwrap()));
        let before = a.preview.as_ref().unwrap().1.clone();
        a.history.dragging = Some(Edit::capture(&a.clip));
        a.drag = 31;
        let snapshot = (*a.clip).clone();
        let start = Instant::now();
        for x in [92, 125, 150, 184, 210, 240, 280, 310, 338, 360] {
            unsafe {
                a.action(0, 31, x, 516);
            }
            assert!(a.preview.is_some());
            if x == 92 {
                assert_eq!(a.clip.scene.blur, 0);
                assert_ne!(a.preview.as_ref().unwrap().1, before);
            }
            std::hint::black_box(&a.preview);
        }
        println!("{}x{} ten preview updates {:?}", w, h, start.elapsed());
        a.finish_drag();
        assert_eq!(a.clip.scene.blur, 100);
        assert!(a.preview.as_ref().unwrap().1 == a.clip.render(0).unwrap());
        assert!(a.preview.as_ref().unwrap().1 != before);
        assert!(snapshot.render(0).unwrap() == before);
        assert_eq!(a.history.undo.len(), 1);
        a.travel(false);
        assert!(a.clip.render(0).unwrap() == before);
        a.travel(true);
        assert_eq!(a.clip.scene.blur, 100);
    }
}

#[test]
fn move_zoom_body_without_scrubbing() {
    let (root, mut a) = fixture("zoom-body");
    let mut cache = cache::Cache::new(&root, Preset::Hd30).unwrap();
    let image = cache.store(&vec![0x201040; 1280 * 720]).unwrap();
    a.clip().frames = cache.append(&image, 598, 2, None).unwrap();
    for start in [0, 200, 460] {
        a.clip().add(start, Some((100., 77.)), true, false);
    }
    let original = a.clip.zooms.clone();
    let id = ZOOM_BASE + 3;
    a.history.dragging = Some(Edit::capture(&a.clip));
    a.drag = id;
    a.trim_origin = (500, 200);
    a.at = 42;
    for (x, start) in [(-200, 120), (2000, 340), (500, 200), (2000, 340)] {
        a.zoom_action(id, x, 780);
        let mut expected = original.clone();
        expected[1].start = start;
        assert!(a.clip.zooms == expected);
        assert_eq!(a.at, 42);
    }
    a.finish_drag();
    assert_eq!(a.history.undo.len(), 1);
    a.travel(false);
    assert!(a.clip.zooms == original);
    a.travel(true);
    assert_eq!(a.clip.zooms[1].start, 340);
}

#[test]
fn draft_crop_apply_and_cancel() {
    let (_, mut a) = fixture("crop");
    a.bounds = Rect(0, 0, 800, 450);
    unsafe {
        a.action(0, 5101, 0, 0);
        a.action(0, 5164, 200, 90);
        assert_eq!(a.clip.source().w, 1280);
        a.action(0, 5152, 0, 0);
        assert!(a.history.undo.is_empty());
        a.action(0, 5101, 0, 0);
        a.action(0, 5164, 200, 90);
        a.action(0, 5151, 0, 0);
    }
    let area = a.clip.source();
    assert_eq!((area.x, area.y, area.w, area.h), (320, 144, 960, 576));
    a.travel(false);
    assert_eq!(a.clip.source().w, 1280);
}
#[test]
fn split_delete_audio_alignment() {
    let (root, mut a) = fixture("split");
    let lanes = &mut a.clip().audio.lanes;
    lanes.video_defined = true;
    lanes.video.push(Piece::new(0, 12, None));
    let path = root.join("samples.pcm");
    let data: Vec<u8> = (0i16..12)
        .flat_map(|i| i.to_le_bytes().repeat(1600))
        .collect();
    fs::write(&path, data).unwrap();
    let sound = Arc::new(Sound {
        file: Arc::new(fs::File::open(path).unwrap()),
        name: "example".into(),
        peaks: vec![0; 12],
    });
    let piece = Piece::new(0, 12, Some(sound));
    lanes.music.push(piece);
    a.selection.active = Some((true, 0));
    a.at = 6;
    unsafe {
        a.action(0, 5612, 0, 0);
    }
    assert_eq!(a.clip.audio.lanes.music[1].offset, 6);
    assert_eq!(a.clip.audio.mix(4799, 2).unwrap(), [5, 5, 6, 6]);
    a.selection.active = Some((false, 0));
    unsafe {
        a.action(0, 5612, 0, 0);
        a.action(0, 5613, 0, 0);
    }
    assert!(a.clip.render(6).unwrap().iter().all(|&v| v == 0));
    assert_eq!(a.clip.audio.mix(4800, 1).unwrap(), [6, 6]);
    a.travel(false);
    assert!(a.clip.audio.lanes.visible(6));
    assert_eq!(a.clip.audio.lanes.video.len(), 2);
}

#[test]
fn overlap_mix_split_mute_and_undo() {
    let (root, mut a) = fixture("layers");
    for (row, value) in [3000i16, 6000, -1000].into_iter().enumerate() {
        let path = root.join(format!("layer-{row}.pcm"));
        fs::write(&path, value.to_le_bytes().repeat(1600 * 12)).unwrap();
        let sound = Arc::new(Sound {
            file: Arc::new(fs::File::open(path).unwrap()),
            name: format!("track-{row}"),
            peaks: vec![100; 12],
        });
        let mut p = Piece::new(row * 2, 12, Some(sound));
        p.row = row;
        a.clip().audio.lanes.music.push(p);
    }
    assert_eq!(a.clip.audio.mix(1599, 2).unwrap(), [3000, 3000, 9000, 9000]);
    assert_eq!(a.clip.audio.mix(3200, 1).unwrap(), [8000, 8000]);
    a.selection.active = Some((true, 1));
    a.at = 6;
    unsafe {
        a.action(0, 5612, 0, 0);
        a.action(0, 5614, 0, 0);
    }
    assert_eq!(a.clip.audio.mix(4799, 2).unwrap(), [8000, 8000, 2000, 2000]);
    a.travel(false);
    assert_eq!(a.clip.audio.mix(4800, 1).unwrap(), [8000, 8000]);
    a.travel(true);
    assert_eq!(a.clip.audio.mix(4800, 1).unwrap(), [2000, 2000]);
}
#[test]
fn workspace_round_trip_and_mapping() {
    let mut s = studio::Studio::default();
    s.layout = studio::Layout::bounded(500, 540);
    s.saved.push(("എന്റെ ഇടം".into(), s.layout));
    s.active = 1;
    s.theme = 3;
    s.language = 1;
    s.keys[6] = 66;
    let mut text = String::new();
    s.encode(&mut text);
    let result = studio::Studio::parse(text.trim_start().lines());
    assert_eq!(result.current(), s.current());
    assert_eq!(result.keys, s.keys);
    assert_eq!((result.theme, result.language), (3, 1));
    for x in [350, 390, 520] {
        for y in [510, 652, 675] {
            let l = studio::Layout::bounded(x, y);
            let r = l.preview((1280, 720), 1.2, 1.);
            assert!(r.0 > x && r.2 < 1440 && r.1 > 99 && r.3 <= y - 60);
            assert!(((r.2 - r.0) as f32 * 1.2 - (r.3 - r.1) as f32 * 16. / 9.).abs() < 4.);
            let tracks = l.tracks(12);
            assert!(tracks.row(tracks.visible) <= 810);
            for i in 0..tracks.visible {
                assert_eq!(tracks.index(tracks.row(i) + 10), i);
            }
        }
    }
}

#[test]
fn gallery_preserves_old_selection_and_deduplicates() {
    let mut s = studio::Studio::default();
    s.wall = PathBuf::from(r"C:\Images\Sun.png");
    let mut raw = String::new();
    s.encode(&mut raw);
    let mut r = studio::Studio::parse(raw.trim_start().lines());
    assert_eq!(r.library, [s.wall.clone()]);
    assert_eq!(r.remember(PathBuf::from(r"c:\images\sun.PNG")), 0);
    assert_eq!(r.remember(PathBuf::from(r"C:\Images\ചിത്രം.jpg")), 1);
    r.wall.clear();
    let mut raw = String::new();
    r.encode(&mut raw);
    let rr = studio::Studio::parse(raw.trim_start().lines());
    assert_eq!(rr.library, r.library);
    assert!(rr.wall.as_os_str().is_empty());
}
#[test]
fn workspace_lane_bounds() {
    for y in 510..=675 {
        for count in 0..=15 {
            let t = studio::Layout::bounded(390, y).tracks(count);
            assert!(t.audio - t.video >= 24);
            assert!(t.row(t.visible) <= 810);
            assert_eq!(t.visible == 0, count == 0);
            for i in 0..t.visible {
                assert_eq!(t.row(i + 1) - t.row(i), 26);
            }
        }
    }
}

#[test]
fn linked_editing_and_levels() {
    let (root, mut a) = fixture("linked");
    let mut video = Piece::new(0, 12, None);
    video.family = 1;
    video.linked = true;
    let lanes = &mut a.clip().audio.lanes;
    lanes.video_defined = true;
    lanes.video.push(video.clone());
    for (i, level) in [8000i16, 2000].into_iter().enumerate() {
        let path = root.join(storage::PCM[i]);
        fs::write(&path, level.to_le_bytes().repeat(12 * 1600)).unwrap();
        let mut audio = video.clone();
        audio.sound = Some(Arc::new(Sound {
            file: Arc::new(fs::File::open(path).unwrap()),
            name: audio::NAMES[i].into(),
            peaks: vec![level as u16; 12],
        }));
        audio.row = i;
        audio.channel = Some(i);
        lanes.music.push(audio);
    }
    assert_eq!(a.tracks_layout().visible, 2);
    a.selection.active = Some((true, 1));
    a.at = 6;
    unsafe {
        a.action(0, 6005, 0, 0);
        a.action(0, 5612, 0, 0);
        assert_eq!(a.clip.audio.lanes.video.len(), 1);
        a.action(0, 6005, 0, 0);
        a.action(0, 5612, 0, 0);
        assert_eq!(a.selection.active, Some((true, 3)));
        assert_eq!(a.clip.audio.lanes.group((true, 3)).len(), 3);
        assert_eq!(a.selected_piece().unwrap().offset, 6);
        a.action(0, 5633, 226, 0);
        a.action(0, 5634, 226, 0);
        assert_eq!(a.clip.audio.mix(4799, 2).unwrap(), [9000, 9000, 8500, 8500]);
        a.action(0, 5614, 0, 0);
        assert_eq!(a.clip.audio.mix(4800, 1).unwrap(), [8000, 8000]);
        a.action(0, 5630, 0, 0);
        a.action(0, 5613, 0, 0);
        assert!(a.clip.audio.lanes.present(7));
        a.travel(false);
        a.selection.active = Some((true, 3));
        a.action(0, 5631, 0, 0);
        a.action(0, 5613, 0, 0);
        assert!(!a.clip.audio.lanes.present(7));
        assert_eq!(a.clip.audio.mix(4800, 1).unwrap(), [0, 0]);
        a.travel(false);
        assert_eq!(a.clip.audio.lanes.group((false, 1)).len(), 3);
        a.travel(true);
        assert_eq!(a.clip.audio.lanes.music.len(), 2);
    }
}

#[test]
fn relink_uses_original_source_time() {
    let (root, mut a) = fixture("alignment");
    let file = root.join("sound.pcm");
    fs::write(
        &file,
        (0i16..12)
            .flat_map(|n| n.to_le_bytes().repeat(1600))
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let mut v = Piece::new(0, 8, None);
    v.family = 1;
    v.linked = true;
    v.offset = 2;
    let mut sound = v.clone();
    sound.sound = Some(Arc::new(Sound {
        file: Arc::new(fs::File::open(file).unwrap()),
        name: "test".into(),
        peaks: vec![1; 12],
    }));
    a.clip().audio.lanes.video.push(v);
    a.clip().audio.lanes.music.push(sound);
    let layout = a.tracks_layout();
    let t = a.track();
    a.begin_piece(5603, t.x(2), layout.audio + 10);
    a.drag_piece(5603, t.x(6));
    assert_eq!(a.clip.audio.lanes.source_tick(4), 2);
    assert_eq!(a.clip.audio.mix(3200, 1).unwrap(), [2, 2]);
    a.edit_link(5630);
    a.begin_piece(5603, t.x(6), layout.audio + 10);
    a.drag_piece(5603, t.x(4));
    assert_eq!(a.clip.audio.mix(3200, 1).unwrap(), [4, 4]);
    assert!(a
        .context_actions()
        .contains(&(5631, "Align audio and link")));
    a.edit_link(5631);
    assert_eq!(a.clip.audio.mix(3200, 1).unwrap(), [2, 2]);
    a.begin_piece(5604, t.x(4), layout.audio + 10);
    a.drag_piece(5604, t.x(6));
    assert_eq!(a.clip.audio.lanes.video[0].offset, 4);
    assert_eq!(a.clip.audio.lanes.source_tick(6), 4);
    assert_eq!(a.clip.audio.mix(4799, 2).unwrap(), [0, 0, 4, 4]);
}

#[test]
fn webcam_intervals_reopen_without_filling_off_time() {
    use std::time::Duration;
    let (root, mut app) = fixture("camera-intervals");
    let folder = storage::Scratch::create(&root, Preset::Hd30).unwrap();
    let start = Instant::now();
    let style = camera::Style::default();
    let mut closing = Vec::new();
    for (ms, value) in [(33, 16), (133, 235)] {
        let mut writer = camera::Recorder::new(&folder, start, (2, 2), style).unwrap();
        let time = start + Duration::from_millis(ms);
        writer
            .push(
                export::device::Frame {
                    time,
                    w: 2,
                    h: 2,
                    data: vec![value, value, value, value, 128, 128],
                },
                style,
            )
            .unwrap();
        closing.push(writer.seal(time + Duration::from_millis(15)));
    }
    for segment in closing {
        segment.finish().unwrap();
    }
    app.clip().scratch = Some(folder);
    app.clip().attach_camera().unwrap();
    let clips = &app.clip.audio.lanes.music;
    assert_eq!(clips.len(), 2);
    assert_eq!(clips[0].row, clips[1].row);
    for tick in 0..12 {
        let active = clips.iter().find(|p| p.contains(tick));
        assert_eq!(active.is_some(), matches!(tick, 2..=3 | 8..=9));
        if let Some(p) = active {
            let visual::Pixels::Capture(frames) = &p.visual.as_ref().unwrap().pixels else {
                panic!()
            };
            let mut data = Vec::new();
            assert!(frames.read(p.local(tick), &mut data).unwrap());
            assert_eq!(data[0], if tick < 4 { 16 } else { 235 });
        }
    }
    unsafe {
        app.release_take();
    }
    assert!(app.clip.frames.is_empty());
    assert!(app.clip.audio.lanes.music.is_empty());
    assert!(app.clip.scratch.is_none());
}

#[test]
fn interrupted_capture_keeps_sources_until_saved() {
    use std::io::Write;
    let (root, _) = fixture("interrupted-cache");
    let folder = storage::Scratch::create(&root, Preset::Hd30).unwrap();
    let path = folder.as_ref().to_owned();
    let mut cache = cache::Cache::capture(&folder, Preset::Hd30).unwrap();
    let pic = cache.store(&vec![0x223344; 1280 * 720]).unwrap();
    cache.append(&pic, 0, 4, None).unwrap();
    folder
        .part("clicks")
        .unwrap()
        .write_all(
            &[
                2u64.to_le_bytes().as_slice(),
                &40f32.to_le_bytes(),
                &50f32.to_le_bytes(),
            ]
            .concat(),
        )
        .unwrap();
    folder
        .part(storage::PCM[1])
        .unwrap()
        .write_all(&777i16.to_le_bytes().repeat(1600))
        .unwrap();
    let start = Instant::now();
    let style = camera::Style::default();
    let mut recorder = camera::Recorder::new(&folder, start, (2, 2), style).unwrap();
    for (ms, y) in [(0, 16), (33, 235)] {
        recorder
            .push(
                export::device::Frame {
                    time: start + std::time::Duration::from_millis(ms),
                    w: 2,
                    h: 2,
                    data: vec![y, y, y, y, 128, 128],
                },
                camera::Style {
                    x: if ms == 0 { 50 } else { -50 },
                    ..style
                },
            )
            .unwrap();
    }
    recorder.finish().unwrap();
    assert!(storage::Scratch::resume(path.clone()).is_err());
    drop(cache);
    drop(folder);
    let (session, preset) = storage::Scratch::resume(path.clone()).unwrap();
    let mut clip = session.recover(preset).unwrap();
    clip.attach_camera().unwrap();
    let footage = clip.audio.lanes.music.last().unwrap();
    assert!(footage.camera.is_some());
    assert_eq!(footage.effect(effects::X, 0), 50);
    assert_eq!(footage.effect(effects::X, 2), -50);
    let visual::Pixels::Capture(frames) = &footage.visual.as_ref().unwrap().pixels else {
        panic!()
    };
    let mut bytes = Vec::new();
    assert!(frames.read(0, &mut bytes).unwrap());
    assert_eq!(bytes[0], 16);
    assert!(frames.read(2, &mut bytes).unwrap());
    assert_eq!(bytes[0], 235);
    assert_eq!(clip.frames.len(), 4);
    assert_eq!(clip.clicks, [(2, (40., 50.))]);
    assert_eq!(clip.audio.channel_row(1), Some(0));
    assert!(clip.audio.lanes.video_defined);
    assert_eq!(clip.audio.lanes.group((false, 0)).len(), 2);
    assert_eq!(
        clip.audio.lanes.music[0].sound.as_ref().unwrap().peaks[0],
        777
    );
    assert_eq!(clip.audio.mix(799, 2).unwrap(), [777, 777, 0, 0]);
    let keep = clip.clone();
    clip.scratch.as_ref().unwrap().saved();
    drop(clip);
    assert!(path.join("data").is_file());
    drop(keep);
    assert!(!path.exists());
}

#[test]
fn visual_and_audio_headers_follow_scrolled_order() {
    let mut a = App::default();
    for row in 0..5 {
        let mut p = Piece::new(0, 60, None);
        p.row = row;
        if row == 1 || row == 3 {
            p.visual = Some(Arc::new(visual::Layer {
                source: None,
                name: String::new(),
                width: 1,
                height: 1,
                ticks: 60,
                pixels: visual::Pixels::Still(vec![0xffffffff]),
            }));
        }
        a.clip().audio.lanes.music.push(p);
    }
    let lanes = &a.clip.audio.lanes;
    assert_eq!(lanes.order(), [3, 1, 0, 2, 4]);
    assert_eq!(
        lanes
            .order()
            .into_iter()
            .map(|row| lanes.label(row))
            .collect::<Vec<_>>(),
        ["V3", "V2", "A1", "A2", "A3"]
    );
    a.scroll_timeline(-1, false, false);
    let layout = a.tracks_layout();
    assert!(layout.row(0) < layout.video && layout.row(1) > layout.video);
    assert_eq!(layout.index(layout.row(1) + 12), 1);
    a.track_control(6105);
    a.track_control(6006);
    assert!(a.clip.audio.lanes.row_state(1).locked);
    assert!(a.clip.audio.lanes.row_state(0).muted);
    a.scroll_timeline(-2, false, false);
    a.track_control(6005);
    assert!(a.clip.audio.lanes.row_state(2).locked);
}

fn solid_layer(color: u32, ticks: usize) -> Piece {
    let mut p = Piece::new(0, ticks, None);
    p.visual = Some(Arc::new(visual::Layer {
        source: None,
        name: "local".into(),
        width: 16,
        height: 9,
        ticks,
        pixels: visual::Pixels::Still(vec![color; 144]),
    }));
    p
}

#[test]
fn primary_append_reorder_trim_and_locked_audio() {
    let (root, mut a) = fixture("primary");
    let mut recorded = Piece::new(0, 12, None);
    recorded.family = 1;
    recorded.linked = true;
    let lanes = &mut a.clip().audio.lanes;
    lanes.video_defined = true;
    lanes.video.push(recorded);
    let path = root.join("append.pcm");
    fs::write(
        &path,
        (1i16..=8)
            .flat_map(|i| i.to_le_bytes().repeat(1600))
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let sound = Sound {
        file: Arc::new(fs::File::open(path).unwrap()),
        name: "source".into(),
        peaks: vec![1; 8],
    };
    a.append_primary(solid_layer(0xff445566, 8), Ok(sound));
    assert_eq!(
        (
            a.clip.duration(),
            a.clip.output_frames(),
            a.clip.output_tick(9)
        ),
        (20, 10, 18)
    );
    assert_eq!(a.clip.render(12).unwrap()[0], 0x445566);
    assert_eq!(a.clip.audio.mix(9600, 1).unwrap(), [1, 1]);
    a.track_control(6005);
    assert!(a.clip().audio.lanes.reorder(1, 0).is_err());
    assert_eq!(a.clip.audio.lanes.video[0].family, 1);
    a.track_control(6005);
    let t = a.track();
    a.begin_piece(5600, t.x(16), a.tracks_layout().video + 10);
    a.history.dragging = Some(Edit::capture(&a.clip));
    a.drag = 5600;
    a.drag_piece(5600, t.x(2));
    a.finish_drag();
    assert_eq!(a.clip.audio.lanes.source_tick(8), 0);
    assert_eq!(a.clip.audio.mix(0, 1).unwrap(), [1, 1]);
    a.travel(false);
    assert_eq!(a.clip.audio.mix(0, 1).unwrap(), [0, 0]);
    a.travel(true);
    assert_eq!(a.clip.audio.lanes.group((false, 0)).len(), 2);
    a.begin_piece(5601, t.x(0), a.tracks_layout().video + 10);
    a.drag_piece(5601, t.x(2));
    assert_eq!(a.clip.audio.mix(1599, 2).unwrap(), [0, 0, 3, 3]);
    a.begin_piece(5602, t.x(8) - 1, a.tracks_layout().video + 10);
    a.drag_piece(5602, t.x(6) - 1);
    assert_eq!(a.clip.audio.mix(4799, 2).unwrap(), [6, 6, 0, 0]);
    assert_eq!(a.clip.audio.lanes.video[0].end, 6);
    assert_eq!(a.clip.audio.lanes.video[1].start, 8);
    assert_eq!(a.clip.frames.len(), 12);
}
#[test]
fn clip_automation_interpolates_and_survives_split() {
    let (_, mut a) = fixture("automation");
    let mut p = Piece::new(0, 12, None);
    p.family = 1;
    a.clip().audio.lanes.video.push(p);
    a.selection.active = Some((false, 0));
    a.effects_action(7033, 0);
    a.at = 8;
    a.effects_action(7043, 98);
    assert_eq!(a.selected_piece().unwrap().effect(effects::OPACITY, 4), 50);
    a.effects_action(7052, 302);
    a.effects_action(7052, 352);
    a.finish_drag();
    assert_eq!(a.at, 10);
    a.at = 4;
    a.edit_piece(5612);
    let p = a.selected_piece().unwrap();
    assert_eq!(p.local(4), 4);
    assert_eq!(p.effect(effects::OPACITY, 4), 60);
    assert_eq!(p.key_times(effects::OPACITY).collect::<Vec<_>>(), [10]);
    a.effects_action(7051, 0);
    assert_eq!(a.at, 10);
    a.effects_action(7033, 0);
    assert_eq!(
        a.selected_piece()
            .unwrap()
            .key_times(effects::OPACITY)
            .count(),
        0
    );
    assert_eq!(a.clip.audio.lanes.video[0].effect(effects::OPACITY, 2), 80);
    a.track_control(6001);
    let before = Edit::capture(&a.clip);
    a.effects_action(7043, 98);
    assert!(before == Edit::capture(&a.clip));
}

#[test]
fn stack_visibility_cropping_and_premultiplied_alpha() {
    let (_, mut a) = fixture("stack");
    a.clip().framing.output = Output::Custom(160, 90);
    let lower = solid_layer(0xff0000ff, 12);
    let mut upper = solid_layer(0x80800000, 12);
    upper.row = 1;
    upper.set_effect(4, 0, 50);
    a.clip().audio.lanes.music = vec![lower, upper];
    let frame = a.clip.render(0).unwrap();
    assert_eq!(frame[30], 0x0000ff);
    assert_eq!(frame[110], 0x80007f);
    a.track_control(6104);
    assert_eq!(a.clip.render(0).unwrap()[110], 0x0000ff);
    a.track_control(6104);
    a.clip().audio.lanes.music[1].set_effect(effects::OPACITY, 0, 0);
    assert_eq!(a.clip.render(0).unwrap()[110], 0x0000ff);
}
#[test]
fn audio_automation_respects_source_time_and_track_levels() {
    let (root, mut a) = fixture("pan");
    let path = root.join("stereo.pcm");
    fs::write(&path, 10000i16.to_le_bytes().repeat(12 * 1600)).unwrap();
    let sound = Arc::new(Sound {
        file: Arc::new(fs::File::open(path).unwrap()),
        name: "pan".into(),
        peaks: vec![10000; 12],
    });
    let mut p = Piece::new(2, 12, Some(sound));
    p.fx.toggle(effects::LEVEL, 0);
    p.fx.set(effects::LEVEL, 8, 0);
    p.fx.set(effects::PAN, 0, -100);
    p.fx.toggle(effects::PAN, 0);
    p.fx.set(effects::PAN, 8, 100);
    a.clip().audio.lanes.music.push(p);
    a.clip().audio.lanes.rows.entry(0).or_default().gain = 50;
    assert_eq!(a.clip.audio.mix(1600, 1).unwrap(), [5000, 0]);
    assert_eq!(a.clip.audio.mix(4800, 1).unwrap(), [2500, 2500]);
    assert_eq!(a.clip.audio.mix(6400, 1).unwrap(), [625, 1250]);
    a.selection.active = Some((true, 0));
    a.at = 6;
    a.edit_piece(5612);
    assert_eq!(a.clip.audio.mix(6400, 1).unwrap(), [625, 1250]);
    a.track_control(6004);
    assert_eq!(a.clip.audio.mix(6400, 1).unwrap(), [0, 0]);
}

#[test]
fn reset_clears_only_one_property_and_undo_restores_all_keys() {
    let (_, mut a) = fixture("reset-effect");
    let mut p = Piece::new(2, 10, None);
    p.offset = 4;
    p.fx = effects::Effects::overlay();
    p.fx.keys.insert((effects::X, 4), -20);
    p.fx.keys.insert((effects::X, 8), 50);
    p.fx.keys.insert((effects::Y, 8), 30);
    a.clip().audio.lanes.video.push(p);
    a.selection.active = Some((false, 0));
    a.at = 4;
    a.clip().audio.lanes.video_lock = true;
    a.effects_action(7060, 0);
    assert_eq!(a.selected_piece().unwrap().effect(effects::X, 6), 50);
    a.clip().audio.lanes.video_lock = false;
    unsafe { a.action(0, 7060, 0, 0) };
    let p = a.selected_piece().unwrap();
    assert!(!p.fx.animated(effects::X));
    assert_eq!(p.effect(effects::X, 2), 0);
    assert_eq!(p.fx.keys[&(effects::Y, 8)], 30);
    assert_eq!(p.effect(effects::SCALE, 6), 40);
    a.travel(false);
    assert_eq!(a.clip.audio.lanes.video[0].fx.keys[&(effects::X, 4)], -20);
    assert_eq!(a.clip.audio.lanes.video[0].fx.keys[&(effects::X, 8)], 50);
    a.travel(true);
    assert_eq!(a.clip.audio.lanes.video[0].effect(effects::X, 6), 0);
    a.selection.active = Some((false, 0));
    a.effects_action(7062, 0);
    assert_eq!(a.selected_piece().unwrap().effect(effects::SCALE, 6), 100);
}

#[test]
fn editor_keys_respect_modals_bindings_and_repeats() {
    use studio::Modifiers::*;
    use KeyRoute::*;
    let (_, mut a) = fixture("space");
    let mut msg = Msg::default();
    msg.id = 0x100;
    msg.w = 32;
    a.tab = 8;
    a.clip().init_recording();
    a.selection.active = Some((false, 0));
    assert_eq!(a.editor_key(&msg, Plain, 0), Action(5));
    msg.l = 1 << 30;
    assert_eq!(a.editor_key(&msg, Plain, 0), Consumed);
    msg.l = 0;
    for id in [0x101, 0x102] {
        msg.id = id;
        assert_eq!(a.editor_key(&msg, Plain, 0), Consumed);
    }
    msg.id = 0x100;
    assert_eq!(a.editor_key(&msg, Other, 0), Pass);
    a.dialog.open = true;
    a.dialog.naming = Some(String::new());
    assert_eq!(a.editor_key(&msg, Plain, 0), Pass);
    a.dialog = Default::default();
    a.selection.menu = true;
    assert_eq!(a.editor_key(&msg, Plain, 0), Pass);
    a.selection.menu = false;
    a.selection.context = Some((0, 0));
    assert_eq!(a.editor_key(&msg, Plain, 0), Pass);
    a.selection.context = None;
    a.recording = Some(Instant::now());
    assert_eq!(a.editor_key(&msg, Plain, 0), Pass);
    a.recording = None;
    a.countdown = Some(PendingStart::Delay(Instant::now(), 3));
    assert_eq!(a.editor_key(&msg, Plain, 0), Pass);
    a.countdown = Some(PendingStart::Camera(Instant::now()));
    assert_eq!(a.editor_key(&msg, Plain, 0), Pass);
    a.countdown = None;
    a.dimension = Some((0, 0));
    assert_eq!(a.editor_key(&msg, Plain, 0), Pass);
    a.dimension = None;
    a.tab = 9;
    a.selection.transition.seconds = Some(String::new());
    assert_eq!(a.editor_key(&msg, Plain, 0), Pass);
    a.selection.transition.seconds = None;
    a.drag = 5304;
    assert_eq!(a.editor_key(&msg, Plain, 0), Pass);
    a.drag = 0;
    a.prefs.shortcuts_off = true;
    assert_eq!(a.editor_key(&msg, Plain, 0), Disabled);
    a.prefs.shortcuts_off = false;
    a.prefs.studio.keys[0] = 80;
    assert_eq!(a.editor_key(&msg, Plain, 0), Pass);
    msg.w = 80;
    assert_eq!(a.editor_key(&msg, Plain, 0), Action(5));
}
#[test]
fn default_workspace_preserves_custom_presets_and_shortcuts() {
    let mut s = studio::Studio::default();
    s.layout = studio::Layout::bounded(488, 570);
    s.saved.push(("Editing".into(), s.layout));
    s.active = 1;
    s.keys[0] = 80;
    let saved = s.saved.clone();
    s.default_workspace();
    assert_eq!(s.layout, studio::Layout::default());
    assert_eq!(s.active, 0);
    assert_eq!(s.saved, saved);
    assert_eq!(s.keys[0], 80);
}
#[test]
fn joins_preserve_duration_handle_limits_and_upper_layers() {
    let (_, mut a) = fixture("joins");
    a.clip().framing.output = Output::Custom(160, 90);
    let mut left = Piece::new(0, 6, None);
    left.family = 1;
    let mut right = solid_layer(0xffff0000, 12);
    right.start = 6;
    let lanes = &mut a.clip().audio.lanes;
    lanes.video_defined = true;
    lanes.video = vec![left, right];
    let original = a.clip.duration();
    let join = a.clip.fit_join(0, true, 60).unwrap();
    assert_eq!((join.before, join.after), (0, 6));
    a.clip().audio.lanes.joins.insert(0, join);
    let middle = a.clip.render(8).unwrap();
    assert_eq!(middle[0], scene::mix(0x231957, 0xff0000, 0.5));
    assert_eq!(a.clip.render(10).unwrap()[0], 0xff0000);
    assert_eq!(a.clip.duration(), original);
    a.clip().audio.lanes.music.push(solid_layer(0xff0000ff, 12));
    assert_eq!(a.clip.render(8).unwrap()[0], 0x0000ff);
    a.clip().audio.lanes.music.clear();
    a.clip().audio.lanes.video[1].start = 8;
    a.reconcile_joins();
    assert!(a.clip.audio.lanes.joins.is_empty());
    assert!(a.clip.fit_join(0, true, 12).is_none());
    let fade = a.clip.fit_join(0, false, 60).unwrap();
    a.clip().audio.lanes.joins.insert(0, fade);
    for t in [4, 6, 8] {
        assert_eq!(a.clip.render(t).unwrap()[0], 0);
    }
    a.selection.transition.selected = Some(0);
    a.tab = 9;
    a.clip().audio.lanes.video_lock = true;
    unsafe {
        a.action(0, 7107, 0, 0);
    }
    assert_eq!(a.clip.audio.lanes.joins.len(), 1);
    a.clip().audio.lanes.video_lock = false;
    unsafe {
        a.action(0, 7107, 0, 0);
    }
    assert!(a.clip.audio.lanes.joins.is_empty());
    a.travel(false);
    assert_eq!(a.clip.audio.lanes.joins.len(), 1);
    a.travel(true);
    assert!(a.clip.audio.lanes.joins.is_empty());
}

#[test]
fn reset_clip_level_preserves_pan_and_track_gain() {
    let (root, mut a) = fixture("reset-volume");
    let path = root.join("levels.pcm");
    fs::write(&path, 1000i16.to_le_bytes().repeat(1600 * 12)).unwrap();
    let mut p = Piece::new(
        0,
        12,
        Some(Arc::new(Sound {
            name: "levels".into(),
            file: Arc::new(fs::File::open(path).unwrap()),
            peaks: vec![1000; 12],
        })),
    );
    p.fx.keys.insert((effects::LEVEL, 0), 20);
    p.fx.keys.insert((effects::LEVEL, 10), 0);
    p.fx.keys.insert((effects::PAN, 0), 100);
    a.clip().audio.lanes.music.push(p);
    a.clip().audio.lanes.rows.entry(0).or_default().gain = 50;
    a.selection.active = Some((true, 0));
    unsafe {
        a.action(0, 7068, 0, 0);
    }
    assert_eq!(a.clip.audio.mix(0, 1).unwrap(), [0, 500]);
    assert!(!a.selected_piece().unwrap().fx.animated(effects::LEVEL));
    assert!(a.selected_piece().unwrap().fx.animated(effects::PAN));
    a.travel(false);
    assert_eq!(a.clip.audio.mix(0, 1).unwrap(), [0, 100]);
    assert_eq!(a.clip.audio.lanes.music[0].fx.keys.len(), 3);
}
#[test]
fn transition_drop_edit_and_reorder_preserve_only_surviving_pairs() {
    let (_, mut a) = fixture("drop");
    let lanes = &mut a.clip().audio.lanes;
    lanes.video_defined = true;
    lanes.video = (0..3)
        .map(|i| Piece::new(i * 60, (i + 1) * 60, None))
        .collect();
    let t = a.track();
    let y = a.tracks_layout().video + 8;
    a.history.dragging = Some(Edit::capture(&a.clip));
    a.drag = 7101;
    a.join_action(7101, t.x(60), y);
    assert!(a.selection.transition.target.is_some());
    a.drop_join();
    a.finish_drag();
    assert_eq!(a.selected_join().unwrap().1.seconds(), 0.5);
    a.join_action(7106, 0, 0);
    a.join_key(49);
    a.join_key(13);
    assert_eq!(a.selected_join().unwrap().1.seconds(), 1.);
    let j = a.selected_join().unwrap().1;
    let (l, _) = a.join_pixels(t, 0, j);
    a.join_action(7104, l, y);
    a.join_action(7104, l + t.x(10) - t.x(0), y);
    a.finish_drag();
    assert_eq!(a.selected_join().unwrap().1.before, j.before - 10);
    let lanes = &mut a.clip().audio.lanes;
    lanes.reorder(2, 0).unwrap();
    assert!(lanes.joins.contains_key(&1));
    lanes.reorder(1, 2).unwrap();
    assert!(lanes.joins.is_empty());
}

fn press_editor_key(a: &mut App, key: usize, mods: studio::Modifiers) {
    let mut m = Msg::default();
    m.id = 0x100;
    m.w = key;
    let KeyRoute::Action(id) = a.editor_key(&m, mods, 0) else {
        panic!("Key {key} was not routed");
    };
    unsafe {
        a.action(0, id, 0, 0);
    }
}
#[test]
fn all_shortcut_routes_and_focus_priority() {
    use studio::Modifiers::*;
    use KeyRoute::*;
    let (_, a) = fixture("routes");
    let mut m = Msg::default();
    for (key, action) in [
        (32, 5),
        (37, 23),
        (39, 24),
        (36, 8),
        (46, 5613),
        (83, 5612),
        (65, 5611),
        (73, 5500),
        (79, 5501),
        (77, 5912),
        (67, 5911),
        (86, 5910),
    ] {
        m.w = key;
        m.id = 0x100;
        m.l = 1;
        for focus in [0, 5, 5910, 7030] {
            assert_eq!(a.editor_key(&m, Plain, focus), Action(action));
        }
        assert_eq!(a.editor_key(&m, Other, 0), Pass);
        m.l = 1 << 30;
        assert_eq!(
            a.editor_key(&m, Plain, 0),
            if matches!(key, 37 | 39) {
                Action(action)
            } else {
                Consumed
            }
        );
        m.id = 0x101;
        assert_eq!(a.editor_key(&m, Plain, 0), Consumed);
    }
    m.id = 0x100;
    m.l = 1;
    for focus in [5304, 5633, 5634] {
        m.w = 32;
        assert_eq!(a.editor_key(&m, Plain, focus), Action(5));
        m.w = 39;
        assert_eq!(a.editor_key(&m, Plain, focus), Pass);
    }
}
#[test]
fn shortcut_actions_share_tool_transport_trim_and_edit_state() {
    use studio::Modifiers::*;
    let (_, mut a) = fixture("commands");
    a.clip().init_recording();
    a.selection.active = Some((false, 0));
    press_editor_key(&mut a, 67, Plain);
    assert!(a.razor_target(5600) && a.razor_target(5603));
    press_editor_key(&mut a, 86, Plain);
    assert!(!a.razor_target(5600));
    press_editor_key(&mut a, 32, Plain);
    assert!(a.playing.is_some());
    press_editor_key(&mut a, 32, Plain);
    assert!(a.playing.is_none());
    press_editor_key(&mut a, 39, Plain);
    press_editor_key(&mut a, 73, Plain);
    assert_eq!(a.clip.trim.0, 2);
    press_editor_key(&mut a, 39, Plain);
    press_editor_key(&mut a, 77, Plain);
    assert!(a.clip.audio.lanes.markers.contains(&4));
    press_editor_key(&mut a, 79, Plain);
    assert_eq!(a.clip.trim.1, Some(6));
    press_editor_key(&mut a, 37, Plain);
    assert_eq!(a.at, 2);
    a.at = 8;
    press_editor_key(&mut a, 36, Plain);
    assert_eq!(a.at, 2);
    press_editor_key(&mut a, 83, Plain);
    assert_eq!(a.clip.audio.lanes.video.len(), 2);
    press_editor_key(&mut a, 46, Plain);
    assert_eq!(a.clip.audio.lanes.video.len(), 1);
    press_editor_key(&mut a, 90, Control);
    assert_eq!(a.clip.audio.lanes.video.len(), 2);
    press_editor_key(&mut a, 90, ControlShift);
    assert_eq!(a.clip.audio.lanes.video.len(), 1);
    press_editor_key(&mut a, 90, Control);
    press_editor_key(&mut a, 89, Control);
    assert_eq!(a.clip.audio.lanes.video.len(), 1);
}
#[test]
fn delete_targets_keyframe_zoom_or_overlay_without_falling_through() {
    use studio::Modifiers::*;
    let (_, mut a) = fixture("delete");
    a.clip().init_recording();
    a.selection.active = Some((false, 0));
    a.selection.advanced = true;
    a.effects_action(7030, 0);
    a.at = 6;
    a.effects_action(7030, 0);
    a.clip().audio.lanes.video_lock = true;
    press_editor_key(&mut a, 46, Plain);
    assert_eq!(a.clip.audio.lanes.video[0].fx.keys.len(), 2);
    a.clip().audio.lanes.video_lock = false;
    press_editor_key(&mut a, 46, Plain);
    press_editor_key(&mut a, 46, Plain);
    assert_eq!(a.clip.audio.lanes.video[0].fx.keys.len(), 1);
    press_editor_key(&mut a, 90, Control);
    assert_eq!(a.clip.audio.lanes.video[0].fx.keys.len(), 2);
    unsafe {
        a.action(0, 10, 0, 0);
    }
    assert_eq!(a.clip.zooms.len(), 1);
    press_editor_key(&mut a, 46, Plain);
    assert!(a.clip.zooms.is_empty());
    a.clip().audio.lanes.music.push(solid_layer(0xff881122, 12));
    a.selection.active = Some((true, 0));
    a.tab = 8;
    press_editor_key(&mut a, 46, Plain);
    assert!(a.clip.audio.lanes.music.is_empty());
    assert_eq!(a.clip.frames.len(), 12);
    press_editor_key(&mut a, 90, Control);
    assert_eq!(a.clip.audio.lanes.music.len(), 1);
}

#[test]
fn webcam_mask_inset_and_stack_preserve_timing() {
    let (_, mut a) = fixture("webcam-layer");
    let mut camera = solid_layer(0xff00ff00, 12);
    camera.set_camera(camera::Style {
        scale: 50,
        padding: 10,
        ..Default::default()
    });
    let mut upper = solid_layer(0xff336699, 10);
    upper.row = 1;
    upper.family = 7;
    upper.linked = true;
    let layer = camera.visual.as_ref().unwrap();
    let rect = layer.rect(&camera, 0, 160, 90);
    let style = camera.camera.unwrap();
    let preview = visual::webcam_bounds(
        style,
        style.crop(layer.width, layer.height),
        Rect(-160, 20, 0, 110),
    );
    assert_eq!(
        (
            preview.0 + 160,
            preview.1 - 20,
            preview.2 + 160,
            preview.3 - 20
        ),
        (rect.0, rect.1, rect.2, rect.3)
    );
    assert_eq!((rect.0, rect.1, rect.2, rect.3), (106, 36, 151, 81));
    let mut pixels = vec![0; 160 * 90];
    layer.draw(&camera, 0, 160, 90, &mut pixels).unwrap();
    assert_eq!(pixels[36 * 160 + 106], 0);
    assert_eq!(pixels[58 * 160 + 128], 0x00ff00);
    a.clip().audio.lanes.music = vec![camera, upper];
    let before = Edit::capture(&a.clip);
    a.clip().audio.lanes.raise(0, true).unwrap();
    a.commit_edit(before);
    assert_eq!(a.clip.audio.lanes.music[0].family, 7);
    assert!(a.clip.audio.lanes.music[0].linked);
    a.travel(false);
    assert!(a.clip.audio.lanes.music[0].camera.is_some());
    a.travel(true);
    assert_eq!(a.clip.audio.lanes.music[0].end, 10);
}

#[test]
fn canvas_text_selection_respects_visibility_and_lock() {
    let (_, mut a) = fixture("canvas-text");
    let piece = type_layer::Typography::new("Title".into(), false).piece(0, 10);
    a.clip().audio.lanes.music.push(piece);
    let (w, h) = a.clip.output();
    a.bounds = Rect(0, 0, w as i32, h as i32);
    let center = (w as i32 / 2, h as i32 / 2);
    assert!(!a.select_text_at(1, center.1));
    assert!(a.select_text_at(center.0, center.1));
    assert_eq!(a.tab, 10);
    a.clip().audio.lanes.rows.entry(0).or_default().locked = true;
    assert!(!a.select_text_at(center.0, center.1));
    let state = a.clip().audio.lanes.rows.entry(0).or_default();
    state.locked = false;
    state.muted = true;
    assert!(!a.select_text_at(center.0, center.1));
}

#[test]
fn text_transform_keyframes_and_resize_preserve_cues() {
    let (_, mut a) = fixture("typography-keys");
    a.clip()
        .audio
        .lanes
        .music
        .push(type_layer::Typography::new("Sample".into(), false).piece(0, 10));
    a.selection.active = Some((true, 0));
    a.tab = 10;
    for i in 0..4 {
        a.effects_action(7030 + i, 0);
        a.effects_action(7040 + i, 200);
        assert_eq!(a.tab, 10);
        assert!(a.selected_piece().unwrap().fx.animated(i));
    }
    let p = a.selected_piece().unwrap();
    let scale = p.effect(effects::SCALE, 0);
    let (w, h) = a.clip.output();
    a.bounds = Rect(0, 0, w as i32, h as i32);
    a.begin_text_resize(0, 0);
    a.layer_action(7340, -200, -200);
    let p = a.selected_piece().unwrap();
    assert!(p.effect(effects::SCALE, 0) > scale);
    assert_eq!((p.start, p.end), (0, 10));
    assert_eq!(p.typography().unwrap().body, "Sample");
}

#[test]
fn recorded_focus_follows_primary_source_after_cuts() {
    let (root, mut a) = fixture("auto-focus");
    let mut cache = cache::Cache::new(&root, Preset::Hd30).unwrap();
    let mut pixels = vec![0x201040; 1280 * 720];
    for row in pixels.chunks_exact_mut(1280).skip(306).take(28) {
        row[706..734].fill(0xeea121);
    }
    let image = cache.store(&pixels).unwrap();
    let clip = a.clip();
    clip.frames = cache.append(&image, 598, 2, None).unwrap();
    clip.init_recording();
    clip.clicks = vec![
        (0, (5., 5.)),
        (42, (400., 300.)),
        (43, (480., 320.)),
        (44, (482., 321.)),
        (50, (800., 400.)),
        (240, (720., 320.)),
        (601, (1279., 719.)),
    ];
    clip.build_clicks(true, false);
    assert_eq!(clip.clicks.len(), 7);
    assert_eq!(clip.zooms.len(), 6);
    assert!(clip
        .zooms
        .windows(2)
        .all(|pair| pair[0].end() <= pair[1].start));
    for z in &clip.zooms {
        let a = z.anchor.unwrap();
        let (x, y, s) = clip.camera(a.tick);
        let (u, v) = z.click.unwrap();
        assert!((s - 1.8).abs() < 0.001);
        assert!((0.0..1280.).contains(&((u - x) * s)));
        assert!((0.0..720.).contains(&((v - y) * s)));
        if a.tick > 0 && a.tick < 598 {
            assert!(((u - x) * s - 640.).abs() < 0.01);
            assert!(((v - y) * s - 360.).abs() < 0.01);
        }
    }
    assert_eq!(clip.camera(50), clip.camera(60));
    assert_eq!(clip.camera(180).2, 1.);
    clip.framing.crop = [1000, 1000, 1000, 1000];
    clip.framing.position = (0.04, -0.03);
    let (x, y, s) = clip.camera(240);
    assert!(((720. - x) * s - 640.).abs() < 0.01 && ((320. - y) * s - 360.).abs() < 0.01);
    clip.audio.lanes.video[0].fx.set(4, 0, 24);
    let (u, v) = clip.visible_center(240);
    assert!(u > 0.5);
    let (left, top, factor) = clip.camera(240);
    let (cx, cy) = clip.source().point(u, v);
    assert!(
        ((720. - left) * factor - cx).abs() < 0.01 && ((320. - top) * factor - cy).abs() < 0.01
    );
    clip.audio.lanes.video[0].fx.set(4, 0, 0);
    let before = Edit::capture(clip);
    let part = |start, end, offset| {
        let mut p = Piece::new(start, end, None);
        p.offset = offset;
        p
    };
    clip.audio.lanes.video = vec![part(0, 40, 200), part(40, 100, 240), part(100, 120, 40)];
    a.commit_edit(before);
    let ticks = |c: &Clip| {
        c.zooms
            .iter()
            .map(|z| z.anchor.unwrap().tick)
            .collect::<Vec<_>>()
    };
    assert_eq!(ticks(&a.clip), [40, 102, 104, 110]);
    assert_eq!(a.clip.camera(40), (x, y, s));
    a.travel(false);
    assert_eq!(ticks(&a.clip), [0, 42, 44, 50, 240, 598]);
    a.travel(true);
    a.clip().trim = (20, Some(90));
    let clip = &a.clip;
    let t = clip.output_tick(10);
    assert_eq!(t, 40);
    let preview = clip.render(40).unwrap();
    let mut export = (**clip).clone();
    let (w, h) = export.encoding.dims(&export);
    export.framing.output = Output::Custom(w, h);
    assert_eq!(preview[(h / 2) * w + w / 2] & 0xffffff, 0xeea121);
    assert!(preview == export.render(t).unwrap());
    let old = Edit::capture(&a.clip);
    a.clip().zooms[0].factor = 2.2;
    a.commit_edit(old);
    let old = Edit::capture(&a.clip);
    a.clip().audio.lanes.video[0].start = 2;
    a.clip().audio.lanes.video[0].offset = 202;
    a.commit_edit(old);
    assert_eq!(a.clip.camera(40).2, 2.2);
    let old = Edit::capture(&a.clip);
    a.clip().zooms[0].manual = Some((640., 360.));
    a.commit_edit(old);
    assert!(a.clip.zooms[0].anchor.is_none());
    assert_eq!(a.clip.zooms[0].manual, Some((640., 360.)));
    a.travel(false);
    assert_eq!(ticks(&a.clip), [40, 102, 104, 110]);
    a.clip().audio.lanes.zoom_hidden = true;
    assert_eq!(a.clip.camera(40).2, 1.);
}
#[test]
fn ducking_pref_defaults_on_and_round_trips() {
    let mut prefs = studio::Studio::default();
    assert!(prefs.ducking.enabled);
    assert_eq!(prefs.ducking.db, 18);
    prefs.ducking = audio::Ducking {
        enabled: false,
        db: 12,
    };
    let mut s = String::new();
    prefs.encode(&mut s);
    assert_eq!(
        studio::Studio::parse(s.lines().skip(1)).ducking,
        prefs.ducking
    );
    for (old, expected) in [(12, 18), (6, 6), (21, 21)] {
        let legacy = s.replace("ducking3 0 12", &format!("ducking2 0 {old}"));
        let migrated = studio::Studio::parse(legacy.lines().skip(1));
        assert!(!migrated.ducking.enabled);
        assert_eq!(migrated.ducking.db, expected);
    }
    assert!(
        studio::Studio::parse(s.replace("ducking3 ", "ducking ").lines().skip(1))
            .ducking
            .enabled
    );
}

#[test]
fn local_avc_overlay_round_trip_with_aac() {
    let (root, mut a) = fixture("overlay-avc");
    let pcm = root.join("tone.pcm");
    let mut samples = Vec::new();
    for i in 0..12 * audio::RATE / FPS {
        let v =
            (8000. * (std::f64::consts::TAU * 440. * i as f64 / audio::RATE as f64).sin()) as i16;
        samples.extend(v.to_le_bytes());
        samples.extend(v.to_le_bytes());
    }
    fs::write(&pcm, samples).unwrap();
    let sound = Sound {
        file: Arc::new(fs::File::open(pcm).unwrap()),
        name: "Tone".into(),
        peaks: vec![8000; 12],
    };
    a.clip()
        .audio
        .lanes
        .music
        .push(Piece::new(0, 12, Some(Arc::new(sound))));
    let path = root.join("local clip 01.MP4");
    export::save(&path, &a.clip, &Progress::default()).unwrap();
    let original = fs::read(&path).unwrap();
    let layer = Arc::new(export::decode_video(&path, &root).unwrap());
    assert_eq!((layer.width, layer.height), a.clip.output());
    assert!(layer.ticks.abs_diff(12) <= 1);
    let extracted = export::extract_audio(&layer, &root).unwrap();
    assert!(extracted.peaks.iter().any(|v| *v > 1000));
    let mut p = Piece::new(2, 10, None);
    p.offset = 2;
    p.visual = Some(layer);
    p.fx = effects::Effects::overlay();
    p.set_effect(effects::X, 2, 10);
    p.set_effect(effects::OPACITY, 2, 75);
    let before = a.clip.render(4).unwrap();
    a.clip().audio.lanes.music.push(p);
    assert!(before != a.clip.render(4).unwrap());
    assert!(a.clip.render(0).unwrap() == a.clip.render(10).unwrap());
    export::save(&root.join("composite.mp4"), &a.clip, &Progress::default()).unwrap();
    assert!(original == fs::read(path).unwrap());
}
#[test]
fn ui_font_and_theme_preferences_are_independent() {
    let mut studio = studio::Studio::default();
    for theme in 7..studio::THEMES.len() {
        for ui_font in 0..studio::FONTS.len() {
            studio.theme = theme;
            studio.ui_font = ui_font;
            let mut encoded = String::new();
            studio.encode(&mut encoded);
            let loaded = studio::Studio::parse(encoded.lines().skip(1));
            assert_eq!((loaded.theme, loaded.ui_font), (theme, ui_font));
            assert_eq!(loaded.keys, studio.keys);
        }
    }
}
