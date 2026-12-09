//! The standard dialog that shows a panic's report on the next start
//! (M29, D0045).

use dovetail::{Callback, CrashReport, Length, View, use_state};
use dovetail_locale::tr;
use dovetail_macros::{component, ui};

use crate::{Dialog, DialogButton, TextField};

/// Says that the application stopped the last time it ran, and shows the
/// report it wrote ([`dovetail::crash_reports`]). The report is in a
/// read-only text box, so it can be read, selected and copied. **Close**
/// marks the report seen and calls `on_close`; Escape does the same.
/// **Copy** puts the whole report on the clipboard, and **Open folder**
/// shows its folder in the file manager.
///
/// Show it at start, before anything else asks the user a question:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{View, use_state};
/// use dovetail_controls::CrashReportDialog;
/// use dovetail_macros::{component, ui};
///
/// #[component]
/// fn Start() -> View {
///   // The newest report not seen yet, while it shows.
///   let shown = use_state(|| dovetail::crash_reports().into_iter().next());
///   match shown.get() {
///     Some(report) => ui! {
///       CrashReportDialog { report: report, on_close: move |()| shown.set(None) }
///     },
///     None => View::fragment([]),
///   }
/// }
/// ```
#[component]
pub fn CrashReportDialog(
  report: CrashReport,
  on_close: Callback<()>,
) -> View {
  let copied = use_state(|| false);
  let app =
    dovetail::identity().map_or_else(|| tr!("crash-the-program"), |i| i.name);
  let close = {
    let report = report.clone();
    let on_close = on_close.clone();
    move || {
      if let Err(e) = report.mark_seen() {
        dovetail::warning!("panic", "the report could not be marked seen: {e}");
      }
      on_close.call(());
    }
  };
  let copy = {
    let text = report.text().to_owned();
    move || {
      if dovetail::set_clipboard_text(&text).is_ok() {
        copied.set(true);
      }
    }
  };
  let open = {
    let folder = report.folder().map(std::path::Path::to_path_buf);
    move || {
      if let Some(folder) = &folder {
        dovetail::open_folder(folder);
      }
    }
  };
  let copy_text = if copied.get() {
    tr!("crash-copied")
  } else {
    tr!("crash-copy")
  };
  let text = report.text().to_owned();
  let content = report_box(text);
  let cancel = close.clone();
  ui! {
    Dialog {
      title: tr!("crash-title", app = app.clone()),
      message: tr!("crash-message", app = app),
      icon: Some(dovetail_image::icons::error()),
      content: Some(content),
      buttons: vec![
        DialogButton::new(tr!("crash-close"), close),
        DialogButton::new(copy_text, copy),
        DialogButton::new(tr!("crash-open-folder"), open),
      ],
      on_cancel: move |()| cancel(),
    }
  }
}

/// The report, in a read-only box that shows ten lines and scrolls.
fn report_box(text: String) -> View {
  ui! {
    TextField {
      value: text,
      multiline: true,
      rows: Some(10),
      width: Length::Fill,
      read_only: true,
      label: tr!("crash-report"),
    }
  }
}
