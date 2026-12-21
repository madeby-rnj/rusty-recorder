use super::*;
#[derive(PartialEq)]
pub struct Edit {
    trim: (usize, Option<usize>),
    zooms: Vec<Zoom>,
    framing: Framing,
    scene: scene::Scene,
}
impl Edit {
    pub fn capture(clip: &Clip) -> Self {
        let mut scene = clip.scene.clone();
        scene.bg = Arc::default();
        Self {
            trim: clip.trim,
            zooms: clip.zooms.clone(),
            framing: clip.framing.clone(),
            scene,
        }
    }
    fn restore(mut self, clip: &mut Clip) {
        if self.scene.id == clip.scene.id && self.scene.blur == clip.scene.blur {
            self.scene.bg = clip.scene.bg.clone();
        } else {
            self.scene.rebuild(clip.preset);
        }
        clip.scene = self.scene;
        clip.zooms = self.zooms;
        clip.trim = self.trim;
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
    pub fn commit_edit(&mut self, old: Edit) {
        if old != Edit::capture(&self.clip) {
            self.history.undo.push(old);
            self.history.redo.clear();
        }
    }
    pub fn finish_drag(&mut self) {
        self.drag = 0;
        if let Some(old) = self.history.dragging.take() {
            self.commit_edit(old);
        }
    }
    pub fn travel(&mut self, redo: bool) {
        if self.recording.is_some() || self.drag != 0 {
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
            self.selected = self.selected.min(self.clip.zooms.len().saturating_sub(1));
            self.playing = None;
            self.preview = None;
            self.status = if redo {
                "Edit restored."
            } else {
                "Edit undone."
            }
            .into();
        }
    }
}
