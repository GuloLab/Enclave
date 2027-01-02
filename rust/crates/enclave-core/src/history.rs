//! Historique d'annulation (50 actions max, renommages externes différés).

use std::sync::Arc;

use crate::store::Store;

/// Action annulable : disposition d'avant, et éventuellement opération de fichier inverse.
#[derive(Clone)]
pub struct Step {
    pub label: String,
    pub before: String,
    pub undo_files: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    pub moved: Option<Vec<(String, Option<String>)>>,
}

impl PartialEq for Step {
    fn eq(&self, other: &Self) -> bool {
        self.label == other.label
            && self.before == other.before
            && self.undo_files.is_some() == other.undo_files.is_some()
            && self.moved == other.moved
    }
}

impl Eq for Step {}

impl std::fmt::Debug for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Step")
            .field("label", &self.label)
            .field("has_undo_files", &self.undo_files.is_some())
            .finish()
    }
}

impl Step {
    pub fn new(label: impl Into<String>, before: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            before: before.into(),
            undo_files: None,
            moved: None,
        }
    }

    pub fn with_files(
        label: impl Into<String>,
        before: impl Into<String>,
        undo_files: Arc<dyn Fn() -> bool + Send + Sync>,
        moved: Option<Vec<(String, Option<String>)>>,
    ) -> Self {
        Self {
            label: label.into(),
            before: before.into(),
            undo_files: Some(undo_files),
            moved,
        }
    }
}

#[derive(Default)]
pub struct History {
    steps: Vec<Step>,
    names: Vec<(String, String)>,
}

impl History {
    pub const MAX: usize = 50;

    pub fn new(past: impl IntoIterator<Item = Step>) -> Self {
        Self {
            steps: past.into_iter().collect(),
            names: Vec::new(),
        }
    }

    pub fn next_label(&self) -> Option<&str> {
        self.steps.last().map(|s| s.label.as_str())
    }

    pub fn push(&mut self, s: Step) {
        self.settle();
        self.steps.push(s);
        if self.steps.len() > Self::MAX {
            self.steps.remove(0);
        }
    }

    pub fn rename(&mut self, old_key: impl Into<String>, new_key: impl Into<String>) {
        self.names.push((old_key.into(), new_key.into()));
    }

    pub fn pop(&mut self) -> Option<Step> {
        self.settle();
        self.steps.pop()
    }

    /// Actions pouvant encore s'annuler après une fermeture (après la dernière opération sur fichiers).
    pub fn kept(&mut self) -> Vec<Step> {
        self.settle();
        let start = self
            .steps
            .iter()
            .rposition(|s| s.undo_files.is_some())
            .map(|i| i + 1)
            .unwrap_or(0);
        self.steps[start..].to_vec()
    }

    fn settle(&mut self) {
        if self.names.is_empty() {
            return;
        }
        let pending = std::mem::take(&mut self.names);
        for step in &mut self.steps {
            if let Ok(mut c) = Store::read(&step.before) {
                let mut changed = false;
                for (old, now) in &pending {
                    changed |= c.rename(old, now, false);
                }
                if changed && let Ok(written) = Store::write(&c) {
                    step.before = written;
                }
            }
        }
    }
}
