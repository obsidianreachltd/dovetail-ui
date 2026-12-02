//! A macOS bundle (M27 plan, step 8): `Info.plist` with the document
//! types, and the bundle's files. `finish` joins the two processors'
//! programs, signs the bundle and makes the disk image, on macOS only.

use crate::identity::Identity;

fn escape(text: &str) -> String {
  text
    .replace('&', "&amp;")
    .replace('<', "&lt;")
    .replace('>', "&gt;")
}

/// The bundle's `Info.plist`.
pub fn info_plist(identity: &Identity) -> String {
  let mut types = String::new();
  let mut exported = String::new();
  for t in &identity.file_types {
    let uti = format!(
      "{}.{}",
      identity.id,
      t.extensions
        .first()
        .map_or("file", String::as_str)
    );
    let role = if t.role == "editor" {
      "Editor"
    } else {
      "Viewer"
    };
    types += &format!(
      "    <dict>\n      <key>CFBundleTypeName</key><string>{}</string>\n      <key>CFBundleTypeRole</key><string>{role}</string>\n      <key>LSHandlerRank</key><string>Owner</string>\n      <key>LSItemContentTypes</key><array><string>{uti}</string></array>\n    </dict>\n",
      escape(&t.name)
    );
    let exts: String = t
      .extensions
      .iter()
      .map(|e| format!("<string>{}</string>", escape(e)))
      .collect();
    exported += &format!(
      "    <dict>\n      <key>UTTypeIdentifier</key><string>{uti}</string>\n      <key>UTTypeDescription</key><string>{}</string>\n      <key>UTTypeConformsTo</key><array><string>public.data</string></array>\n      <key>UTTypeTagSpecification</key><dict>\n        <key>public.filename-extension</key><array>{exts}</array>\n        <key>public.mime-type</key><string>{}</string>\n      </dict>\n    </dict>\n",
      escape(&t.name),
      escape(&t.mime)
    );
  }
  format!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
  <key>CFBundleIdentifier</key><string>{id}</string>\n\
  <key>CFBundleName</key><string>{name}</string>\n\
  <key>CFBundleDisplayName</key><string>{name}</string>\n\
  <key>CFBundleExecutable</key><string>{program}</string>\n\
  <key>CFBundleIconFile</key><string>{program}.icns</string>\n\
  <key>CFBundlePackageType</key><string>APPL</string>\n\
  <key>CFBundleShortVersionString</key><string>{version}</string>\n\
  <key>CFBundleVersion</key><string>{version}</string>\n\
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>\n\
  <key>NSHighResolutionCapable</key><true/>\n\
  <key>NSHumanReadableCopyright</key><string>{publisher}</string>\n\
  <key>LSMinimumSystemVersion</key><string>11.0</string>\n\
  <key>CFBundleDocumentTypes</key>\n  <array>\n{types}  </array>\n\
  <key>UTExportedTypeDeclarations</key>\n  <array>\n{exported}  </array>\n\
</dict>\n</plist>\n",
    id = escape(&identity.id),
    name = escape(&identity.name),
    program = escape(&identity.program),
    version = escape(&identity.version),
    publisher = escape(&identity.publisher),
  )
}

/// The bundle's files, by their paths inside `<name>.app`, with their
/// Unix modes.
pub fn bundle(
  identity: &Identity,
  program: Vec<u8>,
  icns: Vec<u8>,
) -> Vec<(String, Vec<u8>, u32)> {
  vec![
    (
      "Contents/Info.plist".into(),
      info_plist(identity).into_bytes(),
      0o644,
    ),
    ("Contents/PkgInfo".into(), b"APPL????".to_vec(), 0o644),
    (
      format!("Contents/MacOS/{}", identity.program),
      program,
      0o755,
    ),
    (
      format!("Contents/Resources/{}.icns", identity.program),
      icns,
      0o644,
    ),
  ]
}
