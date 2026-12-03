//! A measurement, not a check (M26): how long the editor takes to open a
//! document of about 100,000 words, and to take a key in it. Run it with
//! `cargo test --release -p dovetail-richtext --test large -- --ignored
//! --nocapture`. On the Windows machine M26 was built on it took 109 ms to
//! open and 15.6 ms a key, with fixed-pitch measuring.

extern crate dovetail_core as dovetail;
use dovetail::{View, use_state};
use dovetail_macros::{component, ui};
use dovetail_richtext::*;
use dovetail_testing::{Options, TestUi, role};
use std::time::Instant;

thread_local! { static E: std::cell::Cell<Option<RichEditor>> = const { std::cell::Cell::new(None) }; }

#[component]
fn Large() -> View {
  let editor = use_state(|| {
    let para = "Lorem ipsum dolor sit amet, **consectetur** adipiscing elit, sed do eiusmod tempor incididunt ut labore et *dolore* magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat.";
    // 36 words a paragraph: 2,800 paragraphs is about 100,000 words.
    let md: String = (0..2800).map(|i| format!("{i} {para}\n\n")).collect();
    RichEditor::new(RichDocument::from_markdown(&md))
  }).get();
  E.set(Some(editor));
  ui! { RichTextEditor { editor: editor, label: "Large", height: Some(500.0) } }
}

#[test]
#[ignore = "a measurement: run it in a release build"]
fn a_document_of_100000_words_takes_keys_quickly() {
  let start = Instant::now();
  let mut ui = TestUi::with_options(
    ui! { Large {} },
    Options {
      size: (800.0, 600.0).into(),
      ..Options::default()
    },
  );
  println!("open: {:?}", start.elapsed());
  let words = E
    .get()
    .unwrap()
    .with_document(|d| d.text().split_whitespace().count());
  println!("words: {words}");
  ui.focus(role(dovetail::Role::MultilineTextInput));
  let start = Instant::now();
  for _ in 0..10 {
    ui.type_text("x");
  }
  println!("per key: {:?}", start.elapsed() / 10);
}
