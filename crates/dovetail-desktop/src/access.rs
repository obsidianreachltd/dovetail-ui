//! The accessibility tree (M07): what screen readers and other assistive
//! tools see of a UI window, sent with AccessKit (D0003, D0015).
//!
//! `dovetail-session` describes the tree: which nodes there are, and their
//! roles, names, states and actions (D0027). This module turns that into
//! AccessKit's nodes. It also adds what only AccessKit needs: a text field's
//! text as runs of characters, one for each line, with where each
//! character is, so screen readers can follow the caret.
//!
//! Only nodes that changed since the last update are sent.

use std::collections::HashMap;

use accesskit::{
  Action, ActionData, ActionRequest, Affine, Node, NodeId, Rect as AkRect,
  Role as AkRole, SortDirection, TextPosition, TextSelection, Toggled, TreeId,
  TreeInfo, TreeUpdate,
};
use dovetail_core::{AccessAction, Role, SortOrder};
use dovetail_layout::{BoxKey, Content, Layout, Measure, Rect};
use dovetail_session::{
  AccessId, AccessKind, AccessNode, Numeric, Request, TextField, Toggle,
  named_by_contents,
};

/// The id of the window's own node.
const ROOT: NodeId = NodeId(AccessId::ROOT.number());

/// What a node stands for, to carry out actions on it.
#[derive(Clone, Debug)]
enum Target {
  /// An element.
  Element(BoxKey),
  /// One line of a text field: the field, the byte where the line starts,
  /// and the byte offset of each character in the line, with the line's
  /// end last.
  Run {
    field: BoxKey,
    start: usize,
    offsets: Vec<usize>,
  },
}

/// A window's accessibility tree, as last sent.
#[derive(Default)]
pub(crate) struct Access {
  /// The nodes last sent, to send only changes.
  sent: HashMap<NodeId, Node>,
  /// What each node stands for.
  targets: HashMap<NodeId, Target>,
  /// The tree's details still have to be sent: the first update.
  fresh: bool,
}

fn node_id(id: AccessId) -> NodeId {
  NodeId(id.number())
}

fn node_ids(ids: &[AccessId]) -> Vec<NodeId> {
  ids.iter().copied().map(node_id).collect()
}

fn rect(r: Rect) -> AkRect {
  AkRect::new(
    f64::from(r.x),
    f64::from(r.y),
    f64::from(r.x + r.width),
    f64::from(r.y + r.height),
  )
}

fn ak_role(role: Role) -> AkRole {
  match role {
    Role::None => AkRole::GenericContainer,
    Role::Button => AkRole::Button,
    Role::Switch => AkRole::Switch,
    Role::CheckBox => AkRole::CheckBox,
    Role::TextInput => AkRole::TextInput,
    Role::MultilineTextInput => AkRole::MultilineTextInput,
    Role::Label => AkRole::Label,
    Role::Heading => AkRole::Heading,
    Role::Group => AkRole::Group,
    Role::Image => AkRole::Image,
    Role::MenuBar => AkRole::MenuBar,
    Role::Menu => AkRole::Menu,
    Role::MenuItem => AkRole::MenuItem,
    Role::ListBox => AkRole::ListBox,
    Role::ListBoxOption => AkRole::ListBoxOption,
    Role::Toolbar => AkRole::Toolbar,
    Role::Canvas => AkRole::Canvas,
    Role::TabList => AkRole::TabList,
    Role::Tab => AkRole::Tab,
    Role::TabPanel => AkRole::TabPanel,
    Role::Splitter => AkRole::Splitter,
    Role::ProgressBar => AkRole::ProgressIndicator,
    Role::Dialog => AkRole::Dialog,
    Role::RadioButton => AkRole::RadioButton,
    Role::RadioGroup => AkRole::RadioGroup,
    Role::ComboBox => AkRole::ComboBox,
    Role::SpinButton => AkRole::SpinButton,
    Role::Slider => AkRole::Slider,
    Role::Tooltip => AkRole::Tooltip,
    Role::Link => AkRole::Link,
    Role::StatusBar => AkRole::Status,
    // AccessKit's splitter is ARIA's separator.
    Role::Separator => AkRole::Splitter,
    Role::Tree => AkRole::Tree,
    Role::TreeItem => AkRole::TreeItem,
    Role::Table => AkRole::Table,
    Role::Row => AkRole::Row,
    Role::Cell => AkRole::Cell,
    Role::ColumnHeader => AkRole::ColumnHeader,
    Role::MenuItemCheckBox => AkRole::MenuItemCheckBox,
    Role::MenuItemRadio => AkRole::MenuItemRadio,
    Role::ColourWell => AkRole::ColorWell,
    Role::DateInput => AkRole::DateInput,
    Role::TimeInput => AkRole::TimeInput,
    Role::Grid => AkRole::Grid,
    Role::GridCell => AkRole::GridCell,
  }
}

fn is_text_input(role: Role) -> bool {
  matches!(role, Role::TextInput | Role::MultilineTextInput)
}

/// Turns the session's description into AccessKit's nodes.
struct Translator<'a> {
  layout: &'a Layout,
  measure: &'a dyn Measure,
  nodes: Vec<(NodeId, Node)>,
  targets: HashMap<NodeId, Target>,
}

impl Translator<'_> {
  fn element(
    &mut self,
    n: &AccessNode,
    role: Role,
  ) -> Node {
    let mut node = Node::new(ak_role(role));
    if let Some(bounds) = n.bounds {
      node.set_bounds(rect(bounds));
    }
    if n.actions.focus {
      node.add_action(Action::Focus);
    }
    if n.actions.click {
      node.add_action(Action::Click);
    }
    match n.toggled {
      Some(Toggle::Mixed) => node.set_toggled(Toggled::Mixed),
      Some(Toggle::On) => node.set_toggled(Toggled::True),
      Some(Toggle::Off) => node.set_toggled(Toggled::False),
      None => {},
    }
    match n.numeric {
      Some(Numeric::Range { value, min, max, step }) => {
        node.set_numeric_value(f64::from(value));
        node.set_min_numeric_value(f64::from(min));
        node.set_max_numeric_value(f64::from(max));
        if let Some(step) = step {
          node.set_numeric_value_step(f64::from(step));
        }
      },
      Some(Numeric::Fraction(value)) => {
        node.set_numeric_value(f64::from(value) * 100.0);
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(100.0);
      },
      None => {},
    }
    if n.actions.increment {
      node.add_action(Action::Increment);
    }
    if n.actions.decrement {
      node.add_action(Action::Decrement);
    }
    if n.actions.set_value {
      node.add_action(Action::SetValue);
    }
    if let Some(open) = n.expanded {
      node.set_expanded(open);
    }
    if n.actions.collapse {
      node.add_action(Action::Collapse);
    }
    if n.actions.expand {
      node.add_action(Action::Expand);
    }
    if let Some(value) = &n.value {
      node.set_value(value.clone());
    }
    if let Some(d) = &n.description {
      node.set_description(d.clone());
    }
    if let Some(s) = n.scroll_x {
      node.set_scroll_x(f64::from(s.at));
      node.set_scroll_x_min(0.0);
      node.set_scroll_x_max(f64::from(s.max));
    }
    if let Some(s) = n.scroll_y {
      node.set_scroll_y(f64::from(s.at));
      node.set_scroll_y_min(0.0);
      node.set_scroll_y_max(f64::from(s.max));
    }
    if let Some(p) = n.position_in_set {
      node.set_position_in_set(p);
    }
    if let Some(c) = n.size_of_set {
      node.set_size_of_set(c);
    }
    if let Some(level) = n.level {
      node.set_level(level);
    }
    if let Some(row) = n.row_index {
      node.set_row_index(row);
    }
    if let Some(on) = n.selected {
      node.set_selected(on);
    }
    if n.multiselectable {
      node.set_multiselectable();
    }
    if let Some((rows, columns)) = n.table_size {
      node.set_row_count(rows);
      node.set_column_count(columns);
    }
    if let Some(column) = n.column_index {
      node.set_column_index(column);
    }
    match n.sorted {
      Some(SortOrder::Ascending) => {
        node.set_sort_direction(SortDirection::Ascending)
      },
      Some(SortOrder::Descending) => {
        node.set_sort_direction(SortDirection::Descending)
      },
      None => {},
    }
    if n.modal {
      node.set_modal();
    }
    if n.disabled {
      node.set_disabled();
    }
    if n.busy {
      node.set_busy();
    }
    match n.orientation {
      Some(dovetail_core::Axis::Horizontal) => {
        node.set_orientation(accesskit::Orientation::Horizontal);
      },
      Some(dovetail_core::Axis::Vertical) => {
        node.set_orientation(accesskit::Orientation::Vertical);
      },
      None => {},
    }
    if n.read_only {
      node.set_read_only();
    }
    if let Some(name) = &n.label {
      node.set_label(name.clone());
    }
    if is_text_input(role) {
      if n.actions.edit_text {
        node.add_action(Action::SetTextSelection);
        node.add_action(Action::ReplaceSelectedText);
        node.add_action(Action::SetValue);
      }
      if let (Some(field), Some(key)) = (n.text_field, &n.key) {
        self.text_input(key, field, &mut node);
      }
    } else if !named_by_contents(role) {
      node.set_children(node_ids(&n.children));
    }
    if let Some(c) = n.active_descendant {
      node.set_active_descendant(node_id(c));
    }
    node
  }

  /// A text field: its value, a text run for each piece of each line in
  /// text order, each with its style (M26), and the selection.
  fn text_input(
    &mut self,
    key: &BoxKey,
    field: TextField,
    node: &mut Node,
  ) {
    let boxes = self.layout.boxes();
    let text_box = &boxes[field.text_box];
    let (Content::Text { text, color, .. }, Some(lines)) =
      (&text_box.content, &text_box.lines)
    else {
      return;
    };
    node.set_value(text.to_string());
    let base_colour = *color;
    let ak_colour = |c: dovetail_core::Color| accesskit::Color {
      red: (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
      green: (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
      blue: (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
      alpha: (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    };
    let mut runs = Vec::new();
    // Each run's id, start and character offsets, to place the selection.
    let mut placed: Vec<(NodeId, usize, Vec<usize>)> = Vec::new();
    let last_line = lines.lines.len().saturating_sub(1);
    for (row, line) in lines.lines.iter().enumerate() {
      let mut pieces: Vec<&dovetail_layout::Piece> =
        line.pieces.iter().collect();
      pieces.sort_by_key(|p| p.range.start);
      let last_piece = pieces.len().saturating_sub(1);
      for (k, piece) in pieces.into_iter().enumerate() {
        let start = piece.range.start;
        let part = &text[piece.range.clone()];
        // Characters are grapheme clusters; a line break is one more.
        let mut offsets = dovetail_text::grapheme_boundaries(part);
        if offsets.first() != Some(&0) {
          offsets.insert(0, 0);
        }
        if offsets.last() != Some(&part.len()) {
          offsets.push(part.len());
        }
        let mut lengths: Vec<u8> = offsets
          .windows(2)
          .map(|w| (w[1] - w[0]).min(255) as u8)
          .collect();
        let mut value = part.to_owned();
        let graphemes = self.measure.graphemes(part, piece.style);
        let place = |at: usize| {
          graphemes
            .iter()
            .find(|b| b.0 == at)
            .map_or((0.0, 0.0), |b| (b.1, b.2 - b.1))
        };
        let mut positions: Vec<f32> = offsets[..offsets.len() - 1]
          .iter()
          .map(|&at| place(at).0)
          .collect();
        let mut widths: Vec<f32> = offsets[..offsets.len() - 1]
          .iter()
          .map(|&at| place(at).1)
          .collect();
        if k == last_piece && line.ends_paragraph && row < last_line {
          value.push('\n');
          lengths.push(1);
          positions.push(if piece.rtl { 0.0 } else { piece.width });
          widths.push(0.0);
          offsets.push(part.len() + 1);
        }
        // Words start after spaces.
        let chars: Vec<char> = offsets
          .windows(2)
          .map(|w| value[w[0]..].chars().next().unwrap_or(' '))
          .collect();
        let word_starts: Vec<u8> = (0..chars.len())
          .filter(|&i| {
            i > 0 && !chars[i].is_whitespace() && chars[i - 1].is_whitespace()
          })
          .filter_map(|i| u8::try_from(i).ok())
          .collect();

        let run_id = node_id(AccessId::of(key, runs.len() as u32 + 1));
        let mut run = Node::new(AkRole::TextRun);
        run.set_value(value);
        run.set_character_lengths(lengths);
        run.set_character_positions(positions);
        run.set_character_widths(widths);
        run.set_word_starts(word_starts);
        if piece.rtl {
          run.set_text_direction(accesskit::TextDirection::RightToLeft);
        }
        // Its style (M26).
        run.set_font_size(piece.style.size);
        run.set_font_weight(f32::from(piece.style.weight.0));
        if piece.style.italic {
          run.set_italic();
        }
        let ink = piece.look.color.unwrap_or(base_colour);
        run.set_foreground_color(ak_colour(ink));
        if let Some(bg) = piece.look.background {
          run.set_background_color(ak_colour(bg));
        }
        let decoration = accesskit::TextDecoration {
          style: accesskit::TextDecorationStyle::Solid,
          color: ak_colour(ink),
        };
        if piece.look.underline {
          run.set_underline(decoration);
        }
        if piece.look.strikethrough {
          run.set_strikethrough(decoration);
        }
        if let Some(link) = &piece.look.link {
          run.set_url(link.to_string());
        }
        run.set_bounds(rect(Rect::new(
          text_box.rect.x + piece.x,
          text_box.rect.y + line.y,
          piece.width,
          line.height,
        )));
        self.nodes.push((run_id, run));
        self.targets.insert(
          run_id,
          Target::Run {
            field: key.clone(),
            start,
            offsets: offsets.clone(),
          },
        );
        placed.push((run_id, start, offsets));
        runs.push(run_id);
      }
    }
    node.set_children(runs);

    if let Some((anchor, caret)) = field.selection {
      let position = |byte: usize| {
        // The run that holds the byte; a byte at a line's end belongs to
        // that line, before its line break.
        let (run, line_start, offsets) = placed
          .iter()
          .rev()
          .find(|(_, s, _)| *s <= byte)
          .unwrap_or(&placed[0]);
        let within = byte - line_start;
        let index = offsets
          .iter()
          .position(|&o| o >= within)
          .unwrap_or(offsets.len() - 1);
        TextPosition { node: *run, character_index: index }
      };
      node.set_text_selection(TextSelection {
        anchor: position(anchor),
        focus: position(caret),
      });
    }
  }
}

impl Access {
  /// Starts again from nothing: the next update sends the whole tree, as
  /// when an assistive tool first asks for it.
  pub fn reset(&mut self) {
    self.sent.clear();
    self.fresh = true;
  }

  /// The update for the layout as it is now: every node that changed since
  /// the last update, and where focus is.
  pub fn update(
    &mut self,
    layout: &Layout,
    focus: Option<&BoxKey>,
    title: &str,
    files_over: Option<&BoxKey>,
    scale: f32,
    measure: &dyn Measure,
  ) -> TreeUpdate {
    let tree = dovetail_session::access_tree(layout, focus, title, files_over);
    let mut t = Translator {
      layout,
      measure,
      nodes: Vec::with_capacity(tree.nodes().len()),
      targets: HashMap::new(),
    };
    for n in tree.nodes() {
      let id = node_id(n.id);
      let mut node = match n.kind {
        AccessKind::Window => {
          let mut window = Node::new(AkRole::Window);
          if let Some(title) = &n.label {
            window.set_label(title.clone());
          }
          // Bounds are in logical pixels; the scale makes them physical.
          window.set_transform(Affine::scale(f64::from(scale)));
          window.set_children(node_ids(&n.children));
          window
        },
        AccessKind::Label => {
          let mut node = Node::new(AkRole::Label);
          if let Some(value) = &n.value {
            node.set_value(value.clone());
          }
          if let Some(bounds) = n.bounds {
            node.set_bounds(rect(bounds));
          }
          node
        },
        AccessKind::Image => {
          let mut node = Node::new(AkRole::Image);
          if let Some(label) = &n.label {
            node.set_label(label.clone());
          }
          if let Some(bounds) = n.bounds {
            node.set_bounds(rect(bounds));
          }
          node
        },
        AccessKind::Element(role) => {
          let node = t.element(n, role);
          if let Some(key) = &n.key {
            t.targets.insert(id, Target::Element(key.clone()));
          }
          node
        },
        // A kind added later shows as a plain group until it is mapped.
        _ => Node::new(AkRole::GenericContainer),
      };
      // Right to left, a screen reader reads from the right (M22).
      if n.direction.is_right_to_left() {
        node.set_text_direction(accesskit::TextDirection::RightToLeft);
      }
      t.nodes.push((id, node));
    }

    let focus = node_id(tree.focus());
    let mut changed = Vec::new();
    let mut sent = HashMap::with_capacity(t.nodes.len());
    for (id, node) in t.nodes {
      if self.sent.get(&id) != Some(&node) {
        changed.push((id, node.clone()));
      }
      sent.insert(id, node);
    }
    self.sent = sent;
    self.targets = t.targets;
    let info = std::mem::take(&mut self.fresh).then(|| {
      let mut info = TreeInfo::new(ROOT);
      info.toolkit_name = Some("Dovetail UI".into());
      info.toolkit_version = Some(env!("CARGO_PKG_VERSION").into());
      info
    });
    TreeUpdate {
      nodes: changed,
      tree: info,
      tree_id: TreeId::ROOT,
      focus,
    }
  }

  /// What an action request asks for, if it is one Dovetail carries out.
  pub fn request(
    &self,
    request: &ActionRequest,
  ) -> Option<Request> {
    let target = self.targets.get(&request.target_node)?;
    let Target::Element(key) = target else {
      return None;
    };
    let text = || match &request.data {
      Some(ActionData::Value(v)) => Some(v.to_string()),
      _ => None,
    };
    match request.action {
      Action::Focus => Some(Request::Focus(key.clone())),
      Action::Click => Some(Request::Click(key.clone())),
      // Only an element that opens and closes offers these, and only the
      // one that changes it, so a press does it.
      Action::Expand | Action::Collapse => Some(Request::Click(key.clone())),
      Action::ReplaceSelectedText => Some(Request::Edit(
        key.clone(),
        AccessAction::ReplaceSelection(text()?),
      )),
      Action::SetValue => match &request.data {
        Some(ActionData::NumericValue(n)) => Some(Request::Edit(
          key.clone(),
          AccessAction::SetNumber(*n as f32),
        )),
        _ => Some(Request::Edit(key.clone(), AccessAction::SetValue(text()?))),
      },
      Action::Increment => {
        Some(Request::Edit(key.clone(), AccessAction::Increment))
      },
      Action::Decrement => {
        Some(Request::Edit(key.clone(), AccessAction::Decrement))
      },
      Action::SetTextSelection => {
        let Some(ActionData::SetTextSelection(s)) = &request.data else {
          return None;
        };
        let anchor = self.byte_of(key, &s.anchor)?;
        let caret = self.byte_of(key, &s.focus)?;
        Some(Request::Edit(
          key.clone(),
          AccessAction::SetSelection { anchor, caret },
        ))
      },
      _ => None,
    }
  }

  /// The byte in field `field`'s text at a text position.
  fn byte_of(
    &self,
    field: &BoxKey,
    position: &TextPosition,
  ) -> Option<usize> {
    match self.targets.get(&position.node)? {
      // Character `i` starts at `offsets[i]`, and the last offset is the
      // run's end. A position on a line break is the end of the line's text.
      Target::Run { field: f, start, offsets } if f == field => {
        let i = position
          .character_index
          .min(offsets.len().saturating_sub(1));
        Some(start + offsets.get(i).copied().unwrap_or(0))
      },
      _ => None,
    }
  }
}

#[cfg(test)]
mod tests {
  use std::cell::Cell;

  use accesskit::{Action, ActionData, ActionRequest, Role as AkRole, TreeId};
  use dovetail_core::{
    AccessAction, BuildContext, Callback, Component, Element, ElementKind,
    Role, Signal, TextCursor, Tree, View,
  };
  use dovetail_layout::{FixedPitch, Layout};

  use super::*;

  thread_local! {
    static SCENE: Cell<Option<Signal<View>>> = const { Cell::new(None) };
  }

  struct Scene;

  #[derive(PartialEq)]
  struct SceneProps(View);

  impl Component for Scene {
    type Props = SceneProps;

    fn build(
      props: &SceneProps,
      cx: &mut BuildContext<'_>,
    ) -> View {
      let first = props.0.clone();
      let view = cx.use_state(move || first);
      SCENE.set(Some(view));
      view.get()
    }
  }

  struct Window {
    tree: Tree,
    layout: Layout,
    access: Access,
  }

  impl Window {
    fn new(view: View) -> Self {
      let mut tree = Tree::new();
      tree.mount(View::component::<Scene>(SceneProps(view)));
      let mut w = Window {
        tree,
        layout: Layout::new(),
        access: Access::default(),
      };
      w.layout
        .update(&w.tree, 400.0, 300.0, &FixedPitch::default());
      w.access.reset();
      w
    }

    fn show(
      &mut self,
      view: View,
    ) {
      SCENE.get().unwrap().set(view);
      self.tree.update();
      self
        .layout
        .update(&self.tree, 400.0, 300.0, &FixedPitch::default());
    }

    fn update(
      &mut self,
      focus: Option<&BoxKey>,
    ) -> TreeUpdate {
      self.access.update(
        &self.layout,
        focus,
        "Test",
        None,
        1.5,
        &FixedPitch::default(),
      )
    }

    fn key_of(
      &self,
      role: Role,
    ) -> BoxKey {
      self
        .layout
        .boxes()
        .iter()
        .find(|b| matches!(&b.content, Content::Element(e) if e.role == role))
        .map(|b| b.key.clone())
        .expect("an element with that role")
    }
  }

  fn find(
    update: &TreeUpdate,
    role: AkRole,
  ) -> Vec<(NodeId, Node)> {
    update
      .nodes
      .iter()
      .filter(|(_, n)| n.role() == role)
      .cloned()
      .collect()
  }

  fn button(text: &str) -> View {
    Element::new(ElementKind::Box)
      .role(Role::Button)
      .focusable(true)
      .on_press(Callback::new(|()| {}))
      .children([View::text(text)])
      .into()
  }

  fn column(children: impl IntoIterator<Item = View>) -> View {
    Element::new(ElementKind::Column)
      .children(children)
      .into()
  }

  #[test]
  fn controls_become_nodes_with_roles_names_and_states() {
    let switch: View = Element::new(ElementKind::Row)
      .role(Role::Switch)
      .toggled(true)
      .focusable(true)
      .on_press(Callback::new(|()| {}))
      .children([View::text("Lights")])
      .into();
    let mut w = Window::new(column([
      View::text("Count: 0"),
      View::text("  "),
      button("Increment"),
      switch,
    ]));
    let update = w.update(None);

    let info = update
      .tree
      .as_ref()
      .expect("the first update has the tree");
    assert_eq!(info.root, ROOT);
    assert_eq!(update.tree_id, TreeId::ROOT);
    assert_eq!(update.focus, ROOT, "nothing has focus");
    let (_, window) = &find(&update, AkRole::Window)[0];
    assert_eq!(window.label(), Some("Test"));
    assert_eq!(
      window.children().len(),
      3,
      "the column passes its children up"
    );

    let labels = find(&update, AkRole::Label);
    assert_eq!(
      labels.len(),
      1,
      "blank text is left out, and text in a button or switch is not read twice"
    );
    assert_eq!(labels[0].1.value(), Some("Count: 0"));

    let (_, b) = &find(&update, AkRole::Button)[0];
    assert_eq!(b.label(), Some("Increment"));
    assert!(b.supports_action(Action::Click));
    assert!(b.supports_action(Action::Focus));
    assert!(b.children().is_empty());

    let (_, s) = &find(&update, AkRole::Switch)[0];
    assert_eq!(s.label(), Some("Lights"));
    assert_eq!(s.toggled(), Some(accesskit::Toggled::True));
  }

  #[test]
  fn later_updates_send_only_what_changed_and_follow_focus() {
    let mut w = Window::new(column([
      View::text("Count: 0"),
      button("Increment"),
    ]));
    let first = w.update(None);
    assert_eq!(first.nodes.len(), 3, "window, label and button");

    // Nothing changed: no nodes, but focus is always given.
    let again = w.update(None);
    assert!(again.nodes.is_empty());
    assert!(again.tree.is_none());

    // The count changes: only its label is sent.
    w.show(column([
      View::text("Count: 1"),
      button("Increment"),
    ]));
    let changed = w.update(None);
    assert_eq!(changed.nodes.len(), 1);
    assert_eq!(changed.nodes[0].1.value(), Some("Count: 1"));

    // Focus is the button's node.
    let key = w.key_of(Role::Button);
    let focused = w.update(Some(&key));
    let (button_id, _) = find(&first, AkRole::Button)[0].clone();
    assert_eq!(focused.focus, button_id);
    assert!(focused.nodes.is_empty(), "focus alone sends no nodes");

    // After a reset, the whole tree is sent again.
    w.access.reset();
    let full = w.update(Some(&key));
    assert_eq!(full.nodes.len(), 3);
    assert!(full.tree.is_some());
  }

  fn field(
    text: &str,
    caret: usize,
    anchor: usize,
  ) -> View {
    Element::new(ElementKind::Box)
      .role(Role::MultilineTextInput)
      .label("Notes")
      .focusable(true)
      .on_access(Callback::new(|_: AccessAction| {}))
      .text_cursor(TextCursor {
        caret,
        anchor,
        show_caret: true,
        composing: None,
      })
      .children([View::text(text)])
      .into()
  }

  #[test]
  fn text_fields_are_described_as_lines_with_the_selection() {
    // The e has a combining accent: 3 bytes, but one character.
    let text = "cafe\u{301} au lait\nok";
    let mut w = Window::new(column([field(text, text.len(), 1)]));
    let update = w.update(None);

    let (field_id, f) = find(&update, AkRole::MultilineTextInput)[0].clone();
    assert_eq!(f.label(), Some("Notes"));
    assert_eq!(f.value(), Some(text));
    assert!(f.supports_action(Action::SetTextSelection));
    let runs = find(&update, AkRole::TextRun);
    assert_eq!(runs.len(), 2, "one run for each line");
    let run = |id: NodeId| {
      runs
        .iter()
        .find(|(r, _)| *r == id)
        .unwrap()
        .1
        .clone()
    };
    let first = run(f.children()[0]);
    assert_eq!(first.value(), Some("cafe\u{301} au lait\n"));
    // c, a, f, e and accent, space, a, u, space, l, a, i, t, line break.
    assert_eq!(
      first.character_lengths(),
      &[1, 1, 1, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1][..]
    );
    assert_eq!(first.word_starts(), &[5, 8][..]);
    assert_eq!(first.character_positions().unwrap().len(), 13);
    assert_eq!(run(f.children()[1]).value(), Some("ok"));

    let s = f.text_selection().unwrap();
    assert_eq!(s.anchor.node, f.children()[0]);
    assert_eq!(s.anchor.character_index, 1);
    assert_eq!(s.focus.node, f.children()[1]);
    assert_eq!(s.focus.character_index, 2, "the end of the second line");

    // A selection from a tool comes back as bytes.
    let request = ActionRequest {
      action: Action::SetTextSelection,
      target_tree: TreeId::ROOT,
      target_node: field_id,
      data: Some(ActionData::SetTextSelection(TextSelection {
        anchor: TextPosition {
          node: f.children()[0],
          character_index: 4,
        },
        focus: TextPosition {
          node: f.children()[1],
          character_index: 1,
        },
      })),
    };
    let key = w.key_of(Role::MultilineTextInput);
    let line_two = "cafe\u{301} au lait\n".len();
    assert_eq!(
      w.access.request(&request),
      Some(Request::Edit(
        key.clone(),
        AccessAction::SetSelection { anchor: 6, caret: line_two + 1 }
      ))
    );
    let value = ActionRequest {
      action: Action::SetValue,
      target_tree: TreeId::ROOT,
      target_node: field_id,
      data: Some(ActionData::Value("new".into())),
    };
    assert_eq!(
      w.access.request(&value),
      Some(Request::Edit(key, AccessAction::SetValue("new".into())))
    );
  }

  #[test]
  fn clicks_and_focus_from_tools_name_the_element() {
    let mut w = Window::new(column([button("Go")]));
    let update = w.update(None);
    let (id, _) = find(&update, AkRole::Button)[0].clone();
    let key = w.key_of(Role::Button);
    let ask = |action| ActionRequest {
      action,
      target_tree: TreeId::ROOT,
      target_node: id,
      data: None,
    };
    assert_eq!(
      w.access.request(&ask(Action::Click)),
      Some(Request::Click(key.clone()))
    );
    assert_eq!(
      w.access.request(&ask(Action::Focus)),
      Some(Request::Focus(key))
    );
    assert_eq!(w.access.request(&ask(Action::ScrollIntoView)), None);
  }
  /// A box with a role, a label and nothing else.
  fn with_role(
    role: Role,
    label: &str,
  ) -> Element {
    Element::new(ElementKind::Box)
      .role(role)
      .label(label)
  }

  #[test]
  fn m15_controls_have_their_roles_values_and_states() {
    let range = dovetail_core::ValueRange { min: 0.0, max: 10.0, step: 2.0 };
    let tip: View = Element::new(ElementKind::Box)
      .description("Saves the file")
      .children([button("Save")])
      .into();
    let mut w = Window::new(column([
      with_role(Role::CheckBox, "All")
        .toggled(false)
        .mixed(true)
        .focusable(true)
        .into(),
      with_role(Role::RadioGroup, "Size")
        .children([
          with_role(Role::RadioButton, "Small")
            .toggled(false)
            .into(),
          with_role(Role::RadioButton, "Large")
            .toggled(true)
            .into(),
        ])
        .into(),
      with_role(Role::ComboBox, "Fruit")
        .text_value("Cherry")
        .expanded(false)
        .focusable(true)
        .into(),
      with_role(Role::Slider, "Volume")
        .value_in(4.0, range)
        .focusable(true)
        .on_access(Callback::new(|_: AccessAction| {}))
        .into(),
      with_role(Role::SpinButton, "Copies")
        .value_in(3.0, range)
        .into(),
      with_role(Role::Link, "Help")
        .focusable(true)
        .into(),
      with_role(Role::StatusBar, "Status").into(),
      Element::new(ElementKind::Box)
        .role(Role::Separator)
        .into(),
      with_role(Role::Button, "More")
        .expanded(true)
        .into(),
      tip,
    ]));
    let update = w.update(None);
    let one = |role| {
      let found = find(&update, role);
      assert_eq!(found.len(), 1, "one {role:?}");
      found[0].1.clone()
    };

    let check = one(AkRole::CheckBox);
    assert_eq!(check.toggled(), Some(Toggled::Mixed));
    assert_eq!(one(AkRole::RadioGroup).label(), Some("Size"));
    let radios = find(&update, AkRole::RadioButton);
    let chosen: Vec<Option<bool>> = radios
      .iter()
      .map(|(_, n)| n.is_selected())
      .collect();
    assert_eq!(chosen, [Some(false), Some(true)]);

    let combo = one(AkRole::ComboBox);
    assert_eq!(
      (combo.value(), combo.is_expanded()),
      (Some("Cherry"), Some(false))
    );

    let slider = one(AkRole::Slider);
    assert_eq!(slider.numeric_value(), Some(4.0));
    assert_eq!(slider.min_numeric_value(), Some(0.0));
    assert_eq!(slider.max_numeric_value(), Some(10.0));
    assert_eq!(slider.numeric_value_step(), Some(2.0));
    assert!(slider.supports_action(Action::Increment));
    assert!(slider.supports_action(Action::Decrement));
    assert_eq!(one(AkRole::SpinButton).numeric_value(), Some(3.0));

    assert_eq!(one(AkRole::Link).label(), Some("Help"));
    assert_eq!(one(AkRole::Status).label(), Some("Status"));
    assert_eq!(find(&update, AkRole::Splitter).len(), 1, "the separator");
    let more = find(&update, AkRole::Button)
      .into_iter()
      .find(|(_, n)| n.label() == Some("More"))
      .expect("the section's header");
    assert_eq!(more.1.is_expanded(), Some(true));
    assert!(
      !more.1.supports_action(Action::Collapse),
      "it cannot be pressed"
    );
    // A description with no node of its own goes to the button inside.
    let save = find(&update, AkRole::Button)
      .into_iter()
      .find(|(_, n)| n.label() == Some("Save"))
      .expect("the button in the tooltip");
    assert_eq!(save.1.description(), Some("Saves the file"));
    assert_eq!(more.1.description(), None, "and to nothing else");

    // Tools step a value and set it.
    let (slider_id, _) = find(&update, AkRole::Slider)[0].clone();
    let key = w.key_of(Role::Slider);
    let ask = |action, data| ActionRequest {
      action,
      target_tree: TreeId::ROOT,
      target_node: slider_id,
      data,
    };
    assert_eq!(
      w.access.request(&ask(Action::Increment, None)),
      Some(Request::Edit(key.clone(), AccessAction::Increment))
    );
    assert_eq!(
      w.access.request(&ask(Action::Decrement, None)),
      Some(Request::Edit(key.clone(), AccessAction::Decrement))
    );
    assert_eq!(
      w.access
        .request(&ask(Action::SetValue, Some(ActionData::NumericValue(6.0)))),
      Some(Request::Edit(key, AccessAction::SetNumber(6.0)))
    );
  }

  #[test]
  fn a_scrolling_element_tells_its_scroll_position() {
    let tall: View = Element::new(ElementKind::Box)
      .style(dovetail_core::Style {
        height: dovetail_core::Length::Fixed(400.0),
        ..Default::default()
      })
      .children([button("Inside")])
      .into();
    let scroller: View = Element::new(ElementKind::Box)
      .style(dovetail_core::Style {
        height: dovetail_core::Length::Fixed(100.0),
        clip: true,
        scroll: true,
        ..Default::default()
      })
      .role(Role::Group)
      .label("List")
      .children([tall])
      .into();
    let mut w = Window::new(column([scroller]));
    let key = w.key_of(Role::Group);
    assert!(w.layout.scroll_to(&key, None, Some(120.0)));
    w.layout
      .update(&w.tree, 400.0, 300.0, &FixedPitch::default());
    let update = w.update(None);
    let (_, list) = find(&update, AkRole::Group)[0].clone();
    assert_eq!(list.scroll_y(), Some(120.0));
    assert_eq!(list.scroll_y_min(), Some(0.0));
    assert_eq!(list.scroll_y_max(), Some(300.0));
    assert_eq!(list.scroll_x(), None, "it does not scroll across");
  }

  fn row(
    role: Role,
    text: &str,
    index: usize,
    count: usize,
  ) -> Element {
    Element::new(ElementKind::Row)
      .role(role)
      .item(dovetail_core::ItemPlace { index, count, level: None })
      .children([View::text(text)])
  }

  #[test]
  fn rows_tell_their_place_in_the_whole_collection() {
    // A list of 100,000 rows of which three are made, the middle one
    // selected and current; a tree item; and a table with a header.
    let list: View = Element::new(ElementKind::Column)
      .role(Role::ListBox)
      .label("Parts")
      .focusable(true)
      .multiselect(true)
      .children([
        row(Role::ListBoxOption, "R49999", 49_999, 100_000).into(),
        row(Role::ListBoxOption, "R50000", 50_000, 100_000)
          .selected(true)
          .current(true)
          .into(),
        row(Role::ListBoxOption, "R50001", 50_001, 100_000)
          .selected(false)
          .into(),
      ])
      .into();
    let tree: View = Element::new(ElementKind::Column)
      .role(Role::Tree)
      .focusable(true)
      .children([Element::new(ElementKind::Row)
        .role(Role::TreeItem)
        .item(dovetail_core::ItemPlace { index: 2, count: 7, level: Some(3) })
        .expanded(false)
        .children([View::text("Layer")])
        .into()])
      .into();
    let header = |c: usize, sorted| -> View {
      Element::new(ElementKind::Box)
        .role(Role::ColumnHeader)
        .column(c)
        .sorted(sorted)
        .children([View::text(format!("H{c}"))])
        .into()
    };
    let cell = |c: usize| -> View {
      Element::new(ElementKind::Box)
        .role(Role::Cell)
        .column(c)
        .children([View::text(format!("C{c}"))])
        .into()
    };
    let table: View = Element::new(ElementKind::Column)
      .role(Role::Table)
      .label("Nets")
      .table_size(5001, 2)
      .children([
        Element::new(ElementKind::Row)
          .role(Role::Row)
          .item(dovetail_core::ItemPlace { index: 0, count: 5001, level: None })
          .children([
            header(0, Some(dovetail_core::SortOrder::Descending)),
            header(1, None),
          ])
          .into(),
        Element::new(ElementKind::Row)
          .role(Role::Row)
          .item(dovetail_core::ItemPlace {
            index: 4000,
            count: 5001,
            level: None,
          })
          .children([cell(0), cell(1)])
          .into(),
      ])
      .into();
    let mut w = Window::new(column([list, tree, table]));
    let update = w.update(None);
    let one = |role| find(&update, role)[0].1.clone();

    let options = find(&update, AkRole::ListBoxOption);
    assert_eq!(options.len(), 3);
    let (current_id, middle) = options
      .iter()
      .find(|(_, n)| n.label() == Some("R50000"))
      .cloned()
      .unwrap();
    assert_eq!(middle.position_in_set(), Some(50_001), "counted from 1");
    assert_eq!(middle.size_of_set(), Some(100_000), "of the whole list");
    assert_eq!(middle.is_selected(), Some(true));
    let list = one(AkRole::ListBox);
    assert!(list.is_multiselectable());
    assert_eq!(
      list.active_descendant(),
      Some(current_id),
      "the list says which row the keyboard is on"
    );

    let item = one(AkRole::TreeItem);
    assert_eq!(item.level(), Some(3));
    assert_eq!(item.position_in_set(), Some(3));
    assert_eq!(item.size_of_set(), Some(7));
    assert_eq!(item.is_expanded(), Some(false));
    assert_eq!(item.label(), Some("Layer"));

    let table = one(AkRole::Table);
    assert_eq!(
      (table.row_count(), table.column_count()),
      (Some(5001), Some(2))
    );
    let headers = find(&update, AkRole::ColumnHeader);
    assert_eq!(
      headers[0].1.sort_direction(),
      Some(SortDirection::Descending)
    );
    assert_eq!(headers[1].1.column_index(), Some(1));
    assert_eq!(headers[1].1.sort_direction(), None);
    let rows = find(&update, AkRole::Row);
    assert_eq!(rows[1].1.row_index(), Some(4000));
    let cells = find(&update, AkRole::Cell);
    assert_eq!(cells[1].1.column_index(), Some(1));
    assert_eq!(cells[1].1.label(), Some("C1"));
  }

  #[test]
  fn pictures_are_images_with_labels_or_skipped_as_decoration() {
    use dovetail_core::{Picture, PictureKind};
    let image = |id| {
      Picture::new((), id, PictureKind::Image { width: 40.0, height: 30.0 })
    };
    let icon = |id| Picture::new((), id, PictureKind::Icon { aspect: 1.0 });
    let button = |children: Vec<View>| -> View {
      Element::new(ElementKind::Row)
        .role(Role::Button)
        .focusable(true)
        .children(children)
        .into()
    };
    let view = column([
      // A picture with a label: an image node.
      image(1).label("Company logo").into(),
      // Decoration: nothing.
      image(2).into(),
      icon(3).into(),
      // An icon beside a button's text is decoration; the text names it.
      button(vec![icon(4).into(), View::text("Save")]),
      // An icon-only button is named by its icon's label.
      button(vec![icon(5).label("Close").into()]),
    ]);
    let mut w = Window::new(view);
    let update = w.update(None);
    let images = find(&update, AkRole::Image);
    assert_eq!(images.len(), 1, "only the labelled picture");
    let logo = &images[0].1;
    assert_eq!(logo.label(), Some("Company logo"));
    let b = logo.bounds().expect("bounds");
    assert_eq!((b.width(), b.height()), (40.0, 30.0));
    let names: Vec<_> = find(&update, AkRole::Button)
      .iter()
      .map(|(_, n)| n.label().map(str::to_owned))
      .collect();
    assert_eq!(
      names,
      [
        Some("Save".to_owned()),
        Some("Close".to_owned())
      ]
    );
  }

  #[test]
  fn m25_controls_have_their_roles_values_and_states() {
    let mut w = Window::new(column([
      with_role(Role::Button, "Bold")
        .toggled(true)
        .focusable(true)
        .into(),
      with_role(Role::Menu, "View")
        .children([
          with_role(Role::MenuItemCheckBox, "Grid")
            .toggled(true)
            .into(),
          with_role(Role::MenuItemRadio, "Pen")
            .toggled(false)
            .into(),
        ])
        .into(),
      with_role(Role::ColourWell, "Fill")
        .text_value("#0080ff")
        .focusable(true)
        .into(),
      with_role(Role::DateInput, "Start")
        .text_value("2026-01-20")
        .into(),
      with_role(Role::TimeInput, "Alarm")
        .text_value("09:30")
        .focusable(true)
        .into(),
      with_role(Role::Grid, "Calendar")
        .table_size(6, 7)
        .focusable(true)
        .children([with_role(Role::Row, "")
          .children([
            with_role(Role::GridCell, "Monday 12 January 2026")
              .selected(false)
              .into(),
            with_role(Role::GridCell, "Tuesday 13 January 2026")
              .selected(true)
              .into(),
          ])
          .into()])
        .into(),
    ]));
    let update = w.update(None);
    let one = |role| {
      let found = find(&update, role);
      assert_eq!(found.len(), 1, "one {role:?}");
      found[0].1.clone()
    };
    let bold = one(AkRole::Button);
    assert_eq!(
      bold.toggled(),
      Some(Toggled::True),
      "a pressed toggle button"
    );
    assert_eq!(one(AkRole::MenuItemCheckBox).toggled(), Some(Toggled::True));
    assert_eq!(one(AkRole::MenuItemRadio).toggled(), Some(Toggled::False));
    let well = one(AkRole::ColorWell);
    assert_eq!(
      (well.label(), well.value()),
      (Some("Fill"), Some("#0080ff"))
    );
    assert_eq!(one(AkRole::DateInput).value(), Some("2026-01-20"));
    assert_eq!(one(AkRole::TimeInput).value(), Some("09:30"));
    let grid = one(AkRole::Grid);
    assert_eq!((grid.row_count(), grid.column_count()), (Some(6), Some(7)));
    let days: Vec<Option<bool>> = find(&update, AkRole::GridCell)
      .iter()
      .map(|(_, n)| n.is_selected())
      .collect();
    assert_eq!(days, [Some(false), Some(true)]);
  }

  #[test]
  fn a_busy_element_is_a_busy_node_even_without_a_role() {
    let view: View = Element::new(ElementKind::Box)
      .busy(true)
      .children([View::text("Loading")])
      .into();
    let mut w = Window::new(column([view]));
    let update = w.update(None);
    let busy: Vec<_> = find(&update, AkRole::GenericContainer)
      .into_iter()
      .filter(|(_, n)| n.is_busy())
      .collect();
    assert_eq!(busy.len(), 1, "one busy node");
  }

  #[test]
  fn styled_text_runs_carry_their_styles_and_links() {
    use dovetail_core::{FontWeight, RichText, SpanStyle, TextSpan};
    let text = "plain bold link";
    let rich = RichText {
      spans: vec![
        TextSpan {
          start: 6,
          end: 10,
          style: SpanStyle {
            weight: Some(FontWeight::BOLD),
            italic: true,
            ..SpanStyle::default()
          },
        },
        TextSpan {
          start: 11,
          end: 15,
          style: SpanStyle {
            underline: true,
            link: Some(std::rc::Rc::from("https://example.com")),
            ..SpanStyle::default()
          },
        },
      ],
      paragraphs: Vec::new(),
    };
    let view: View = Element::new(ElementKind::Box)
      .role(Role::MultilineTextInput)
      .label("Notes")
      .read_only(true)
      .focusable(true)
      .rich_text(rich)
      .children([View::text(text)])
      .into();
    let mut w = Window::new(column([view]));
    let update = w.update(None);
    let (_, field) = find(&update, AkRole::MultilineTextInput)[0].clone();
    assert!(field.is_read_only());
    let runs = find(&update, AkRole::TextRun);
    let values: Vec<Option<&str>> =
      runs.iter().map(|(_, r)| r.value()).collect();
    assert_eq!(
      values,
      [
        Some("plain "),
        Some("bold"),
        Some(" "),
        Some("link")
      ]
    );
    let bold = &runs[1].1;
    assert_eq!(bold.font_weight(), Some(700.0));
    assert!(bold.is_italic());
    assert_eq!(runs[0].1.font_weight(), Some(400.0));
    assert!(!runs[0].1.is_italic());
    let link = &runs[3].1;
    assert_eq!(link.url(), Some("https://example.com"));
    assert!(link.underline().is_some());
  }
}
