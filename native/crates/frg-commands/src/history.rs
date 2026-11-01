use frg_core::Document;

pub const DEFAULT_STEPS: usize = 50;
const MAX_BYTES: usize = 1024 * 1024 * 1024;

fn approx_bytes(doc: &Document) -> usize {
    doc.meshes
        .iter()
        .map(|m| {
            let n = m.positions.len();
            n * 12 + m.normals.len() * 12 + m.uvs.len() * 8 + m.indices.len() * 4 + m.skin.len() * n * 20 + m.morphs.iter().map(|x| x.positions.len() * 24).sum::<usize>()
        })
        .sum::<usize>()
        + doc.nodes.len() * 128
}

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<(String, Document, usize)>,
    redo: Vec<(String, Document, usize)>,
}

impl History {
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub fn record(&mut self, label: &str, before: Document) {
        self.redo.clear();
        let size = approx_bytes(&before);
        self.undo.push((label.to_string(), before, size));
        let mut total: usize = self.undo.iter().map(|e| e.2).sum();
        while self.undo.len() > 1 && (self.undo.len() > DEFAULT_STEPS || total > MAX_BYTES) {
            total = total.saturating_sub(self.undo.remove(0).2);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, current: &mut Document) -> Option<String> {
        let (label, before, _) = self.undo.pop()?;
        let size = approx_bytes(current);
        self.redo.push((label.clone(), std::mem::replace(current, before), size));
        Some(label)
    }

    pub fn redo(&mut self, current: &mut Document) -> Option<String> {
        let (label, after, _) = self.redo.pop()?;
        let size = approx_bytes(current);
        self.undo.push((label.clone(), std::mem::replace(current, after), size));
        Some(label)
    }
}
