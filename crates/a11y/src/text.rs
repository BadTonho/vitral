//! Editable text as AccessKit's text runs: one or more for each visual line.

use accesskit::{Node, NodeId, Rect, Role, TextDirection, TextPosition, TextSelection};
use std::{collections::HashMap, ops::Range};
use vitral_view::{ElementId, TextContent, TextLine};

/// The most characters one run describes: AccessKit counts words by bytes.
const RUN_LIMIT: usize = 255;

/// Runs are not elements, so their ids come from a range element ids never reach.
const FIRST_RUN_ID: u64 = 1 << 63;

struct Run {
    id: NodeId,
    /// Where the run starts in the text.
    start: usize,
    /// The length in bytes of each of its characters.
    lengths: Vec<usize>,
}

/// The runs of every editable text, with ids that stay the same between updates.
#[derive(Default)]
pub(crate) struct Runs {
    ids: HashMap<(ElementId, usize), NodeId>,
    next: u64,
    current: HashMap<ElementId, Vec<Run>>,
}

impl Runs {
    /// Forgets the runs described, keeping their ids.
    pub fn clear(&mut self) {
        self.current.clear();
    }

    /// Forgets the ids of runs of elements that are gone.
    pub fn retain(&mut self, present: impl Fn(ElementId) -> bool) {
        self.ids.retain(|(element, _), _| present(*element));
    }

    fn id(&mut self, element: ElementId, index: usize) -> NodeId {
        let next = &mut self.next;
        *self.ids.entry((element, index)).or_insert_with(|| {
            *next += 1;
            NodeId(FIRST_RUN_ID + *next)
        })
    }

    /// Makes the runs of `content` the children of `input` and sets its selection. Returns
    /// the run nodes.
    pub fn describe(
        &mut self,
        element: ElementId,
        content: &TextContent,
        input: &mut Node,
    ) -> Vec<(NodeId, Node)> {
        let mut runs = Vec::new();
        let mut nodes: Vec<(NodeId, Node)> = Vec::new();
        for line in &content.lines {
            let first_of_line = nodes.len();
            for (range, characters) in chunks(line) {
                let id = self.id(element, nodes.len());
                let mut node = Node::new(Role::TextRun);
                let text = content.text.get(range.clone()).unwrap_or_default();
                node.set_value(text.to_owned());
                let chunk = &line.characters[characters.clone()];
                let left = chunk.first().map_or(0.0, |character| character.x);
                let width: f32 = chunk.iter().map(|character| character.width).sum();
                let bounds = line.bounds;
                node.set_bounds(Rect {
                    x0: f64::from(bounds.origin.x + left),
                    y0: f64::from(bounds.origin.y),
                    x1: f64::from(bounds.origin.x + left + width),
                    y1: f64::from(bounds.bottom()),
                });
                node.set_text_direction(TextDirection::LeftToRight);
                let lengths: Vec<usize> = chunk.iter().map(|character| character.length).collect();
                node.set_character_lengths(
                    lengths
                        .iter()
                        .map(|length| u8::try_from(*length).unwrap_or(u8::MAX))
                        .collect::<Vec<_>>(),
                );
                node.set_character_positions(
                    chunk
                        .iter()
                        .map(|character| character.x - left)
                        .collect::<Vec<_>>(),
                );
                node.set_character_widths(
                    chunk
                        .iter()
                        .map(|character| character.width)
                        .collect::<Vec<_>>(),
                );
                node.set_word_starts(
                    line.word_starts
                        .iter()
                        .filter(|start| characters.contains(start))
                        .map(|start| u8::try_from(start - characters.start).unwrap_or(u8::MAX))
                        .collect::<Vec<_>>(),
                );
                // Pieces of one long line belong together.
                if nodes.len() > first_of_line
                    && let Some((previous_id, previous)) = nodes.last_mut()
                {
                    previous.set_next_on_line(id);
                    node.set_previous_on_line(*previous_id);
                }
                runs.push(Run {
                    id,
                    start: range.start,
                    lengths,
                });
                nodes.push((id, node));
            }
        }
        input.set_children(nodes.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        if let (Some(anchor), Some(focus)) = (
            position(&runs, content.anchor),
            position(&runs, content.focus),
        ) {
            input.set_text_selection(TextSelection { anchor, focus });
        }
        self.current.insert(element, runs);
        nodes
    }

    /// The byte offset in an element's text of a position in one of its runs.
    pub fn offset(&self, element: ElementId, position: TextPosition) -> Option<usize> {
        let run = self
            .current
            .get(&element)?
            .iter()
            .find(|run| run.id == position.node)?;
        let before: usize = run.lengths.iter().take(position.character_index).sum();
        Some(run.start + before)
    }
}

/// A line's bytes and characters, split so no run has too many.
fn chunks(line: &TextLine) -> Vec<(Range<usize>, Range<usize>)> {
    let count = line.characters.len();
    let mut chunks = Vec::new();
    let mut byte = line.range.start;
    let mut first = 0;
    loop {
        let last = (first + RUN_LIMIT).min(count);
        let length: usize = line.characters[first..last]
            .iter()
            .map(|character| character.length)
            .sum();
        chunks.push((byte..byte + length, first..last));
        byte += length;
        first = last;
        if first >= count {
            return chunks;
        }
    }
}

/// The run and character at the byte offset `offset`. An offset at the end of a line
/// without a line break belongs to the start of the next one.
fn position(runs: &[Run], offset: usize) -> Option<TextPosition> {
    let index = runs
        .iter()
        .rposition(|run| run.start <= offset)
        .unwrap_or(0);
    let run = runs.get(index)?;
    let mut byte = run.start;
    let mut character_index = 0;
    for length in &run.lengths {
        if byte >= offset {
            break;
        }
        byte += length;
        character_index += 1;
    }
    Some(TextPosition {
        node: run.id,
        character_index,
    })
}
