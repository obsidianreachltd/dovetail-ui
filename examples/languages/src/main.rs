//! M22 example: a small seed shop in English, German and Arabic.
//!
//! Its words are messages in `messages/`, with a placeholder and a plural.
//! Its numbers and dates are written as the language writes them, and the
//! form reads numbers typed that way. In Arabic the window is mirrored.
//!
//! - `cargo run -p example-languages` opens it in the system's language.
//!   The Language menu changes it while it runs.
//! - `DOVETAIL_LOCALE=ar cargo run -p example-languages` opens it in
//!   Arabic, whatever the system's language.
//! - `cargo run -p example-languages -- --self-test` chooses each language
//!   from the menu, and checks the words, the formats and the mirroring.

use std::process::ExitCode;

use dovetail::commands::{CommandScope, Commands, Menu, MenuBar};
use dovetail::controls::{DateField, NumberField, TextField};
use dovetail::locale::{
  DateFormat, DateStyle, Localised, NumberFormat, locale, tr,
};
use dovetail::prelude::*;
use dovetail::{Date, Edges, Element, ElementKind, Locale, Style};

mod self_test;

// The words, from `messages/`. `complete` makes the tests fail when German
// or Arabic lacks one of English's messages.
dovetail::locale::messages!(complete);

/// What a packet of seeds costs.
const PRICE: f64 = 2.5;

/// The languages the menu offers: each named in itself, as people look
/// for their own.
pub(crate) const LANGUAGES: [(&str, &str, &str); 3] = [
  ("language.en", "en-GB", "English"),
  ("language.de", "de-DE", "Deutsch"),
  ("language.ar", "ar-EG", "العربية"),
];

/// The window: the language chosen from the menu, or the system's until
/// one is.
#[component]
fn App() -> View {
  let chosen = use_state(|| None::<Locale>);
  ui! {
    Localised {
      locale: chosen.get(),
      Shop { chosen: chosen }
    }
  }
}

/// The shop, in the language `Localised` gives it.
#[component]
fn Shop(chosen: Signal<Option<Locale>>) -> View {
  let name = use_state(String::new);
  let packets = use_state(|| 3.0f32);
  let delivery = use_state(|| Date::new(2026, 12, 24));
  // The language shown now, for the menu's dot.
  let shown = locale();
  let commands = use_state(move || {
    let mut commands = Commands::new();
    for (id, tag, title) in LANGUAGES {
      let language = Locale::parse(tag).expect("a language tag");
      commands = commands.define(id, title, None, move || {
        chosen.set(Some(language));
      });
    }
    commands
  })
  .get();
  for (id, tag, _) in LANGUAGES {
    let on = shown.language() == &tag[..2];
    commands.on_when(id, move || on);
  }

  let menus = vec![
    LANGUAGES
      .iter()
      .fold(Menu::new(tr!("menu-language")), |m, (id, _, _)| {
        m.command(*id)
      }),
  ];
  let count = packets.get().max(0.0) as u32;
  let numbers = NumberFormat::current();
  let total = numbers.fixed(f64::from(count) * PRICE, 2);
  let greeting = if name.get().trim().is_empty() {
    tr!("greeting-anyone")
  } else {
    tr!("greeting", name = name.get().trim())
  };
  let delivery_text = delivery.get().map(|d| {
    tr!(
      "delivery",
      date = DateFormat::current().date(d, DateStyle::Long)
    )
  });

  let form = ui! {
    Column {
      gap: 12.0,
      Text { value: tr!("title"), size: Some(22.0) }
      Text { value: greeting }
      TextField {
        value: name.get(),
        on_change: move |v| name.set(v),
        label: tr!("name"),
      }
      Row {
        gap: 8.0,
        NumberField {
          value: packets.get(),
          on_change: move |v| packets.set(v),
          min: 0.0,
          max: 999.0,
          label: tr!("packets"),
        }
        Button {
          text: tr!("add-packet"),
          kind: ButtonKind::Filled,
          on_click: move |_| packets.update(|n| *n += 1.0),
        }
      }
      Text { value: tr!("basket", count = count) }
      Text { value: tr!("total", total = total) }
      DateField {
        value: delivery.get(),
        on_change: move |d| delivery.set(Some(d)),
        label: tr!("delivery-date"),
      }
      Text { value: delivery_text.unwrap_or_default() }
    }
  };
  ui! {
    CommandScope {
      commands: commands,
      Column {
        gap: 0.0,
        MenuBar { commands: commands, menus: menus }
        { padded(form) }
      }
    }
  }
}

fn padded(view: View) -> View {
  Element::new(ElementKind::Box)
    .style(Style {
      padding: Edges::all(20.0),
      ..Style::default()
    })
    .children([view])
    .into()
}

fn main() -> ExitCode {
  if std::env::args().any(|a| a == "--self-test") {
    return self_test::run();
  }
  match dovetail::run("Languages", ui! { App {} }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("languages: {e}");
      ExitCode::FAILURE
    },
  }
}
