//! Linux (M27 plan, step 10): a `.desktop` file, the MIME types, icons at
//! the hicolor theme's sizes, and scripts that install them under
//! `~/.local`, all in a `.tar.gz`.

use crate::identity::Identity;

/// The `.desktop` file.
pub fn desktop_file(identity: &Identity) -> String {
  let mimes: String = identity
    .file_types
    .iter()
    .map(|t| format!("{};", t.mime))
    .collect();
  format!(
    "[Desktop Entry]\nType=Application\nVersion=1.5\nName={name}\nComment={comment}\nExec={program} %F\nIcon={id}\nTerminal=false\nCategories=Office;\nMimeType={mimes}\nStartupWMClass={id}\n",
    name = identity.name,
    comment = identity.description,
    program = identity.program,
    id = identity.id,
  )
}

/// The shared-mime-info XML for the application's own types.
pub fn mime_xml(identity: &Identity) -> String {
  let mut s = String::from(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n",
  );
  for t in &identity.file_types {
    s += &format!(
      "  <mime-type type=\"{}\">\n    <comment>{}</comment>\n    <icon name=\"{}\"/>\n",
      t.mime,
      t.name,
      t.mime.replace('/', "-")
    );
    for e in &t.extensions {
      s += &format!("    <glob pattern=\"*.{e}\"/>\n");
    }
    s += "  </mime-type>\n";
  }
  s + "</mime-info>\n"
}

/// The install script: everything under `~/.local`, then the desktop's
/// caches updated where their tools are.
pub fn install_script(identity: &Identity) -> String {
  let (name, id, program) = (&identity.name, &identity.id, &identity.program);
  [
    "#!/bin/sh".to_owned(),
    format!("# Installs {name} for this user, under ~/.local."),
    "set -e".into(),
    "here=$(cd \"$(dirname \"$0\")\" && pwd)".into(),
    "data=${XDG_DATA_HOME:-$HOME/.local/share}".into(),
    format!(
      "mkdir -p \"$HOME/.local/bin\" \"$data/applications\" \"$data/mime/packages\" \"$data/{id}\""
    ),
    format!("cp \"$here/{program}\" \"$data/{id}/{program}\""),
    format!("ln -sf \"$data/{id}/{program}\" \"$HOME/.local/bin/{program}\""),
    format!(
      "sed \"s|^Exec=.*|Exec=$data/{id}/{program} %F|\" \"$here/{id}.desktop\" > \"$data/applications/{id}.desktop\""
    ),
    format!("cp \"$here/{id}.xml\" \"$data/mime/packages/{id}.xml\""),
    "cp -r \"$here/icons\" \"$data/\"".into(),
    "command -v update-desktop-database >/dev/null && update-desktop-database \"$data/applications\" || true".into(),
    "command -v update-mime-database >/dev/null && update-mime-database \"$data/mime\" || true".into(),
    "command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -f -t \"$data/icons/hicolor\" || true".into(),
    format!("echo \"{name} is installed.\""),
    String::new(),
  ]
  .join("\n")
}

/// The uninstall script.
pub fn uninstall_script(identity: &Identity) -> String {
  let (name, id, program) = (&identity.name, &identity.id, &identity.program);
  let mut lines = vec![
    "#!/bin/sh".to_owned(),
    format!("# Takes {name} away again."),
    "data=${XDG_DATA_HOME:-$HOME/.local/share}".into(),
    format!("rm -rf \"$data/{id}\""),
    format!(
      "rm -f \"$HOME/.local/bin/{program}\" \"$data/applications/{id}.desktop\" \"$data/mime/packages/{id}.xml\""
    ),
  ];
  for s in crate::icons::HICOLOR_SIZES {
    lines.push(format!(
      "rm -f \"$data/icons/hicolor/{s}x{s}/apps/{id}.png\""
    ));
    for t in &identity.file_types {
      lines.push(format!(
        "rm -f \"$data/icons/hicolor/{s}x{s}/mimetypes/{}.png\"",
        t.mime.replace('/', "-")
      ));
    }
  }
  lines.push("command -v update-desktop-database >/dev/null && update-desktop-database \"$data/applications\" || true".into());
  lines.push("command -v update-mime-database >/dev/null && update-mime-database \"$data/mime\" || true".into());
  lines.push(format!("echo \"{name} is uninstalled.\""));
  lines.push(String::new());
  lines.join("\n")
}
