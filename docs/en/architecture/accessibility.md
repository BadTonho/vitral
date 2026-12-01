# Accessibility Architecture

Three layers, so that each can be tested without the ones above it.

## Semantics in `vitral-view`

Elements carry a role and properties (`Semantics`, reactive like other properties). `ViewTree::semantics` lists a `SemanticTree`: roles implied by content (text, editors, scroll containers, images) are filled in, containers without meaning are flattened, hidden elements and `semantics_hidden` subtrees are left out, overlays appear under their owner (while a modal one is open, only it and what is above it are listed), and radio buttons and list options are numbered. Names come from the label, then the labelling element, then the content, for the roles named after it; text used as a name is not repeated. Editable text reports its content as shown (passwords masked), its selection and its visual lines with the place of each character.

`ViewTree::perform_semantic_action` rejects elements that are gone, hidden or disabled. The element's control sees the action first, so a number field can check a dictated value; otherwise the tree focuses, clicks, scrolls into view or edits text, applying the same rules as the keyboard.

The vocabulary is Vitral's own, so AccessKit's changes stay out of `vitral-view` and the harness queries roles without it.

## `vitral-a11y`

`AccessibilityTree` turns a `SemanticTree` into AccessKit updates, sending only the nodes that changed and always where focus is. Editable text gets a `TextRun` child per visual line, split every 255 characters, which is what lets screen readers follow the caret. Requests become `SemanticAction`s; text positions are translated back to byte offsets. Its tests feed every update to `accesskit_consumer`, which rejects malformed trees.

## The platform

Each window gets an `accesskit_winit` adapter. It must exist before the window is first shown, so windows are created hidden and shown afterwards. The tree is only listed while an assistive technology is listening, so applications without one pay nothing. Every window event goes to the adapter first; after each frame, what changed is sent.
