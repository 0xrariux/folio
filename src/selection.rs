use crate::{
    editor::EditorBlock,
    state::{Panel, State},
};
use folio::document::{Kind, NoteBlock, join_rich_parts, rich_slice};
use rune::{ClipboardContent, InputPress, Key, Mods, PointerEvent, Tx};
use std::{collections::BTreeSet, ops::Range};

#[derive(Clone, PartialEq, Eq)]
struct TextPoint {
    id: String,
    offset: usize,
}

struct TextDrag {
    origin: TextPoint,
    end: Option<TextPoint>,
    held: bool,
}

#[derive(Default)]
pub struct Selection {
    pub ids: BTreeSet<String>,
    pub anchor: Option<String>,
    pub clipboard: Vec<NoteBlock>,
    text: Option<TextDrag>,
}
impl Selection {
    pub fn clear(&mut self) {
        self.ids.clear();
        self.anchor = None;
        self.clear_text();
    }

    pub fn clear_text(&mut self) {
        self.text = None;
    }
}

impl State {
    pub fn press_block_text(&mut self, id: &str, press: &InputPress) {
        // A text press returns ownership of Copy from the block toolbar to the editor.
        self.selection.clear();
        let mods = press.mods();
        if press.touch() || press.clicks() != 1 || mods.shift || mods.cmd || mods.ctrl || mods.alt {
            return;
        }
        if let Some(offset) = press.offset() {
            self.selection.text = Some(TextDrag {
                origin: TextPoint {
                    id: id.into(),
                    offset,
                },
                end: None,
                held: true,
            });
        }
    }

    pub fn blur_block_text(&mut self, id: &str) {
        if self
            .selection
            .text
            .as_ref()
            .is_some_and(|text| text.origin.id == id)
        {
            self.selection.clear_text();
        }
    }

    pub fn move_over_block_text(&mut self, id: &str, point: PointerEvent, tx: &mut Tx) {
        let Some(text) = &mut self.selection.text else {
            return;
        };
        if !point.pressing {
            text.held = false;
        }
        if !text.held || point.touch() {
            return;
        }
        if text.origin.id == id {
            text.end = None;
            return;
        }
        let origin = text.origin.clone();
        let id = id.to_owned();
        tx.text_offset_at(
            crate::editor::input_key(&id),
            point.window_x,
            point.window_y,
            move |s: &mut State, offset, _| {
                if let Some(text) = &mut s.selection.text
                    && text.origin == origin
                    && let Some(offset) = offset
                {
                    text.end = Some(TextPoint { id, offset });
                }
            },
        );
    }

    pub fn selected_text_ranges(
        &self,
        order: impl Iterator<Item = usize>,
        visible: &[bool],
    ) -> Vec<(usize, Range<usize>)> {
        let Some(TextDrag {
            origin,
            end: Some(end),
            ..
        }) = &self.selection.text
        else {
            return Vec::new();
        };
        let indices = order
            .filter(|&i| visible[i] && self.blocks[i].data.kind.has_editor())
            .collect::<Vec<_>>();
        let position = |point: &TextPoint| {
            indices
                .iter()
                .position(|&i| self.blocks[i].data.id == point.id)
        };
        let (Some(a), Some(b)) = (position(origin), position(end)) else {
            return Vec::new();
        };
        let (first, last) = if a < b { (origin, end) } else { (end, origin) };
        let selected = &indices[a.min(b)..=a.max(b)];
        selected
            .iter()
            .map(|&i| {
                let block = &self.blocks[i];
                let start = if block.data.id == first.id {
                    first.offset
                } else {
                    0
                };
                let end = if block.data.id == last.id {
                    last.offset
                } else {
                    block.edit.text.len()
                };
                (i, start..end)
            })
            .filter(|(i, range)| self.blocks[*i].edit.text.get(range.clone()).is_some())
            .collect()
    }

    pub fn handle_text_selection_key(&mut self, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
        let Some(text) = &self.selection.text else {
            return false;
        };
        if text.end.is_none() {
            return false;
        }
        let command = event.edit_command();
        if command == Some('c') {
            let ranges =
                self.selected_text_ranges(self.block_order().into_iter(), &self.visible_blocks());
            if ranges.is_empty() {
                return false;
            }
            let fragments = ranges
                .into_iter()
                .map(|(i, range)| rich_slice(&self.blocks[i].edit, range))
                .collect::<Vec<_>>();
            let plain = fragments
                .iter()
                .map(|part| part.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let html = fragments
                .iter()
                .map(|part| part.to_html())
                .collect::<String>();
            tx.copy_rich(ClipboardContent::new(plain).with_html(html));
            return true;
        }
        let origin = text.origin.clone();
        self.selection.clear_text();
        if let Some(block) = self
            .blocks
            .iter_mut()
            .find(|block| block.data.id == origin.id)
        {
            block.edit.set_caret(origin.offset);
        }
        // Don't act on only the focused field when a selection spans multiple fields.
        matches!(event.key, Key::Escape | Key::Backspace | Key::Delete) || command == Some('x')
    }
}

impl State {
    pub fn select_block(&mut self, id: &str, mods: Mods) -> bool {
        if !mods.shift && !mods.cmd && !mods.ctrl {
            return false;
        }
        self.selection.clear_text();
        if mods.shift {
            let anchor = self
                .selection
                .anchor
                .as_ref()
                .or(self.active.as_ref())
                .cloned()
                .unwrap_or_else(|| id.into());
            if let (Some(a), Some(b)) = (
                self.blocks.iter().position(|b| b.data.id == anchor),
                self.blocks.iter().position(|b| b.data.id == id),
            ) {
                let visible = self.visible_blocks();
                let order = self.block_order();
                if let (Some(a), Some(b)) = (
                    order.iter().position(|&i| i == a),
                    order.iter().position(|&i| i == b),
                ) {
                    self.selection.ids = order[a.min(b)..=a.max(b)]
                        .iter()
                        .filter(|&&i| visible[i])
                        .map(|&i| self.blocks[i].data.id.clone())
                        .collect();
                }
            }
        } else {
            if self.selection.ids.is_empty() {
                self.selection.anchor = Some(id.into());
            }
            if !self.selection.ids.insert(id.into()) {
                self.selection.ids.remove(id);
            }
        }
        if self.selection.anchor.is_none() {
            self.selection.anchor = Some(id.into());
        }
        self.active = Some(id.into());
        self.panel = Panel::Closed;
        true
    }
    pub fn selected_indices(&self) -> BTreeSet<usize> {
        let mut result = BTreeSet::new();
        for (i, b) in self.blocks.iter().enumerate() {
            if self.selection.ids.contains(&b.data.id) {
                result.extend(i..self.block_end(i));
            }
        }
        result
    }
    pub fn copy_selected(&mut self) -> String {
        let indices = self.selected_indices();
        self.selection.clipboard = indices
            .iter()
            .map(|&i| {
                let mut b = self.blocks[i].data.clone();
                b.html = self.blocks[i].edit.to_html();
                b
            })
            .collect();
        self.selection
            .clipboard
            .iter()
            .map(NoteBlock::plain_text)
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn paste_selected(&mut self, tx: &mut Tx) {
        if self.selection.clipboard.is_empty() {
            return;
        }
        let at = self
            .active
            .as_ref()
            .and_then(|id| self.blocks.iter().position(|b| &b.data.id == id))
            .map_or(self.blocks.len(), |i| self.block_end(i));
        let copies: Vec<_> = self
            .selection
            .clipboard
            .iter()
            .cloned()
            .map(|mut b| {
                b.id = uuid::Uuid::new_v4().to_string();
                EditorBlock::from(b)
            })
            .collect();
        self.selection.ids = copies.iter().map(|b| b.data.id.clone()).collect();
        self.active = copies.first().map(|b| b.data.id.clone());
        self.blocks.splice(at..at, copies);
        self.commit_blocks(true);
        self.focus_active(tx);
    }
    pub fn duplicate_selected(&mut self, tx: &mut Tx) {
        self.copy_selected();
        if let Some(i) = self.selected_indices().last().copied() {
            self.active = Some(self.blocks[i].data.id.clone());
        }
        self.paste_selected(tx);
    }
    pub fn delete_selected(&mut self, tx: &mut Tx) {
        let indices = self.selected_indices();
        if indices.is_empty() {
            return;
        }
        for i in indices.into_iter().rev() {
            self.blocks.remove(i);
        }
        if self.blocks.is_empty() {
            self.blocks
                .push(EditorBlock::from(NoteBlock::new(Kind::Text)));
        }
        self.selection.clear();
        self.active = self.blocks.first().map(|b| b.data.id.clone());
        self.commit_blocks(true);
        self.focus_active(tx);
    }
    pub fn transform_selected(&mut self, kind: Kind) {
        for i in self.selected_indices() {
            self.blocks[i].data.kind = kind;
            self.blocks[i].data.collapsed = false;
            self.blocks[i].data.number_start = None;
        }
        self.commit_blocks(true);
    }

    /// Only merge adjacent, explicitly selected leaves. Never absorb a folded
    /// subtree, a task's completion state or an embedded file into plain text.
    pub fn mergeable_notes(&self) -> Option<Range<usize>> {
        let ids = &self.selection.ids;
        if ids.len() < 2 {
            return None;
        }
        let start = self.blocks.iter().position(|b| ids.contains(&b.data.id))?;
        let end = start + ids.len();
        let indent = self.blocks[start].data.indent;
        let selected = self.blocks.get(start..end)?;
        if self.blocks.get(end).is_some_and(|b| b.data.indent > indent)
            || !selected.iter().all(|b| {
                ids.contains(&b.data.id)
                    && b.data.indent == indent
                    && matches!(b.data.kind, Kind::Text | Kind::Bullet | Kind::Numbered)
                    && b.data.target_id.is_none()
                    && b.data.asset.is_none()
                    && b.data.embedded.is_none()
            })
        {
            return None;
        }
        Some(start..end)
    }

    pub fn merge_selected_notes(&mut self, tx: &mut Tx) {
        let Some(range) = self.mergeable_notes() else {
            return;
        };
        let joined = join_rich_parts(self.blocks[range.clone()].iter().map(|b| &b.edit), "\n");
        let first = &mut self.blocks[range.start];
        first.edit = joined;
        let id = first.data.id.clone();
        self.blocks.drain(range.start + 1..range.end);
        self.selection.clear();
        self.set_list_kind(&id, Kind::Text, tx);
    }

    pub fn move_selected(&mut self, down: bool) {
        let indices = self.selected_indices();
        if indices.is_empty() {
            return;
        }
        let first = *indices.first().unwrap();
        let last = *indices.last().unwrap();
        if (!down && first == 0) || (down && last + 1 == self.blocks.len()) {
            return;
        }
        // Treat selected blocks as one group, preserving their order and every subtree.
        let slot = if down {
            self.block_end(last + 1)
        } else {
            let level = self.blocks[first].data.indent;
            (0..first)
                .rev()
                .find(|&i| self.blocks[i].data.indent <= level)
                .unwrap_or(0)
        };
        self.reorder_selection(slot);
    }
    pub fn reorder_selection(&mut self, slot: usize) {
        let indices = self.selected_indices();
        if indices.is_empty() || indices.contains(&slot) {
            return;
        }
        let insert = slot.saturating_sub(indices.iter().filter(|&&i| i < slot).count());
        let mut selected = Vec::new();
        let mut remaining = Vec::new();
        for (i, b) in self.blocks.drain(..).enumerate() {
            if indices.contains(&i) {
                selected.push(b);
            } else {
                remaining.push(b);
            }
        }
        remaining.splice(insert..insert, selected);
        self.blocks = remaining;
        self.commit_blocks(true);
    }
}

impl State {
    pub fn handle_selection_key(&mut self, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
        if self.selection.ids.is_empty() {
            return false;
        }
        match event.key {
            rune::Key::Escape => {
                self.selection.clear();
                true
            }
            rune::Key::Backspace | rune::Key::Delete => {
                self.delete_selected(tx);
                true
            }
            rune::Key::Command('a') => {
                self.selection.ids = self
                    .blocks
                    .iter()
                    .zip(self.visible_blocks())
                    .filter(|(_, visible)| *visible)
                    .map(|(b, _)| b.data.id.clone())
                    .collect();
                true
            }
            rune::Key::Command('c') => {
                let plain = self.copy_selected();
                tx.copy_rich(
                    rune::ClipboardContent::new(plain)
                        .with_html(folio::outline::html(&self.selection.clipboard)),
                );
                true
            }
            rune::Key::Command('d') => {
                self.duplicate_selected(tx);
                true
            }
            rune::Key::Command('v') => {
                let page = self.selected.clone();
                tx.read_clipboard(move |s: &mut State, content, tx| {
                    if s.selected != page {
                        return;
                    }
                    let saved = s
                        .selection
                        .clipboard
                        .iter()
                        .map(NoteBlock::plain_text)
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !s.selection.clipboard.is_empty() && content.text() == saved {
                        s.paste_selected(tx);
                    } else if let Some(id) = s.active.clone() {
                        s.selection.clear();
                        if !s.paste_into_block(&id, content, tx)
                            && let Some(code) = s
                                .blocks
                                .iter_mut()
                                .find(|b| b.data.id == id && b.data.kind == Kind::Code)
                        {
                            code.edit.paste(content.text());
                            s.commit_blocks(true);
                        }
                    }
                });
                true
            }
            rune::Key::Up | rune::Key::Down if event.mods.alt && event.mods.shift => {
                self.move_selected(event.key == rune::Key::Down);
                true
            }
            _ => false,
        }
    }
}
