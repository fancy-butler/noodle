// Noodle — undo and redo for things you edit (the tracker's song, the drum patterns).
// It watches the value once a frame: whenever it differs from last time, the old value goes on
// the undo stack. So every way of changing it (keys, mouse, buttons, a pad recording) is undoable
// without each one having to remember to save a step.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

pub struct History<T> {
    last: Option<T>,
    undo: Vec<T>,
    redo: Vec<T>,
    cap: usize,
}

impl<T: Clone + PartialEq> Default for History<T> {
    fn default() -> Self {
        History { last: None, undo: Vec::new(), redo: Vec::new(), cap: 100 }
    }
}

impl<T: Clone + PartialEq> History<T> {
    /// Call once a frame with the current value.
    pub fn track(&mut self, cur: &T) {
        match &self.last {
            None => self.last = Some(cur.clone()),
            Some(l) if l != cur => {
                let old = self.last.replace(cur.clone()).unwrap();
                self.undo.push(old);
                if self.undo.len() > self.cap {
                    self.undo.remove(0);
                }
                self.redo.clear();
            }
            _ => {}
        }
    }

    /// The value to go back to, if there is one.
    pub fn undo(&mut self, cur: &T) -> Option<T> {
        let v = self.undo.pop()?;
        self.redo.push(cur.clone());
        self.last = Some(v.clone());
        Some(v)
    }

    pub fn redo(&mut self, cur: &T) -> Option<T> {
        let v = self.redo.pop()?;
        self.undo.push(cur.clone());
        self.last = Some(v.clone());
        Some(v)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_the_edits() {
        let mut h = History::default();
        let mut v = 1;
        h.track(&v);
        v = 2;
        h.track(&v);
        h.track(&v); // no change, no step
        v = 3;
        h.track(&v);
        v = h.undo(&v).unwrap();
        assert_eq!(v, 2);
        h.track(&v); // the undo itself isn't a new edit
        v = h.undo(&v).unwrap();
        assert_eq!(v, 1);
        assert!(h.undo(&v).is_none());
        v = h.redo(&v).unwrap();
        assert_eq!(v, 2);
        v = 9; // a new edit drops the redo
        h.track(&v);
        assert!(!h.can_redo());
        assert_eq!(h.undo(&v), Some(2));
    }
}
