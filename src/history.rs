use super::*;
#[derive(PartialEq)]
pub struct Edit {
    pub lanes: Lanes,
    trim: (usize, Option<usize>),
    pub zooms: Vec<Zoom>,
    automatic: crate::auto_zoom::Settings,
    framing: Framing,
    scene: scene::Scene,
}
impl Edit {
    pub fn capture(clip: &Clip) -> Self {
        Self {
            trim: clip.trim,
            lanes: clip.audio.lanes.clone(),
            zooms: clip.zooms.clone(),
            automatic: clip.automatic.clone(),
            framing: clip.framing.clone(),
            scene: clip.scene.settings(),
        }
    }
    fn restore(self, clip: &mut Clip) {
        clip.scene.restore(self.scene, clip.preset);
        clip.zooms = self.zooms;
        clip.automatic = self.automatic;
        clip.trim = self.trim;
        clip.audio.lanes = self.lanes;
        clip.framing = self.framing;
    }
}
#[derive(Default)]
pub struct History {
    pub undo: Vec<Edit>,
    pub redo: Vec<Edit>,
    pub dragging: Option<Edit>,
}
impl App {
    pub fn sync_duration(&mut self) {
        let count = self.clip.duration();
        self.at = self.clip.sample_at(self.at.min(count.saturating_sub(1)));
        if self.clip.trim.0 >= count {
            self.clip().trim = Default::default();
        }
        if self.clip.trim.1.is_some_and(|v| v > count) {
            self.clip().trim.1 = None;
        }
        self.reveal_playhead();
        self.preview = None;
        self.filmstrip = Default::default();
    }
    pub fn commit_edit(&mut self, old: Edit) {
        self.reconcile_joins();
        self.reconcile_clicks(&old);
        if old != Edit::capture(&self.clip) {
            self.history.undo.push(old);
            self.history.redo.clear();
        }
    }
    pub fn finish_drag(&mut self) {
        if self.dialog.divider.take().is_some() {
            self.apply_studio(self.prefs.studio.clone());
        }
        if let Some(blur) = self.polish.blur.take() {
            self.apply_blur(blur);
            self.polish.last_blur = None;
        }
        let clips = matches!(self.drag, 5600..=5605);
        if matches!(self.drag, 5600 | 5602 | 5603 | 5605) {
            self.timeline.extent = self.track().count;
        }
        self.drag = 0;
        if clips {
            self.sync_duration();
        }
        self.selection.transition.end_drag();
        self.selection.origin = None;
        self.selection.key_drag = None;
        self.selection.placement = None;
        self.letters.resize = None;
        self.view_anchor = None;
        if let Some(old) = self.history.dragging.take() {
            self.commit_edit(old);
        }
    }
    pub fn travel(&mut self, redo: bool) {
        if self.draft.is_some() || self.recording.is_some() || self.drag != 0 {
            return;
        }
        let (from, to) = if redo {
            (&mut self.history.redo, &mut self.history.undo)
        } else {
            (&mut self.history.undo, &mut self.history.redo)
        };
        if let Some(edit) = from.pop() {
            to.push(Edit::capture(&self.clip));
            edit.restore(self.clip());
            self.timeline.extent = 0;
            self.sync_duration();
            let image = self
                .clip
                .scene
                .image
                .as_ref()
                .map(|img| img.path.clone())
                .unwrap_or_default();
            self.selection.transition = Default::default();
            self.selection.key_focus = false;
            self.selection.active = None;
            self.selected = self.selected.min(self.clip.zooms.len().saturating_sub(1));
            self.playing = None;
            self.preview = None;
            let image = if image.as_os_str().is_empty()
                || self
                    .prefs
                    .studio
                    .library
                    .iter()
                    .any(|path| wallpaper::same(path, &image))
            {
                image
            } else {
                let c = self.clip();
                c.scene.image = None;
                c.scene.id = 0;
                c.scene.rebuild(c.preset);
                PathBuf::new()
            };
            if image != self.prefs.studio.wall {
                let mut settings = self.prefs.studio.clone();
                settings.wall = image;
                if !self.apply_studio(settings) {
                    return;
                }
            }
            self.status = if redo {
                "Edit restored."
            } else {
                "Edit undone."
            }
            .into();
        }
    }
}
