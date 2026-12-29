//! Undo/redo stacks of change sets.
use crate::edit::ChangeSet;
use crate::model::Document;

#[derive(Debug, Default, Clone)]
pub struct History {
    undo: Vec<ChangeSet>,
    redo: Vec<ChangeSet>,
    limit: usize,
}

impl History {
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit,
        }
    }
    pub fn push(&mut self, cs: ChangeSet) {
        self.redo.clear();
        self.undo.push(cs);
        if self.limit > 0 && self.undo.len() > self.limit {
            self.undo.remove(0);
        }
    }
    /// Add `cs` to the newest undo step instead of making a new one.
    pub fn join(&mut self, cs: ChangeSet) {
        self.redo.clear();
        match self.undo.last_mut() {
            Some(top) => top.changes.extend(cs.changes),
            None => self.undo.push(cs),
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|c| c.label.as_str())
    }
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|c| c.label.as_str())
    }

    /// Revert the last change set. Returns it so callers can update caches.
    pub fn undo(&mut self, doc: &mut Document) -> Option<ChangeSet> {
        let cs = self.undo.pop()?;
        cs.apply(doc, false);
        self.redo.push(cs.clone());
        Some(cs)
    }
    pub fn redo(&mut self, doc: &mut Document) -> Option<ChangeSet> {
        let cs = self.redo.pop()?;
        cs.apply(doc, true);
        self.undo.push(cs.clone());
        Some(cs)
    }
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}
