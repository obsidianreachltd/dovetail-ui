//! A Windows program's resources (M27, D0035): its icon, its version
//! details and its manifest, written into the finished program with
//! `dovetail_desktop::install::update_resources`, which works with the
//! MSVC and GNU toolchains alike.

use dovetail_desktop::install::Resource;

use crate::icons;
use crate::identity::Identity;

/// `RT_ICON`.
pub const RT_ICON: u16 = 3;
/// `RT_GROUP_ICON`.
pub const RT_GROUP_ICON: u16 = 14;
/// `RT_VERSION`.
pub const RT_VERSION: u16 = 16;
/// `RT_MANIFEST`.
pub const RT_MANIFEST: u16 = 24;
/// US English, the language the resources are given in.
const LANGUAGE: u16 = 0x0409;

fn pad4(b: &mut Vec<u8>) {
  while !b.len().is_multiple_of(4) {
    b.push(0);
  }
}

fn utf16z(text: &str) -> Vec<u8> {
  text
    .encode_utf16()
    .chain([0])
    .flat_map(u16::to_le_bytes)
    .collect()
}

/// One node of `VS_VERSIONINFO`: its key, its value, and the nodes inside
/// it. `text` says whether the value is text, whose length is counted in
/// characters.
fn node(
  key: &str,
  value: &[u8],
  text: bool,
  children: &[Vec<u8>],
) -> Vec<u8> {
  let mut b = vec![0; 6];
  b.extend(utf16z(key));
  pad4(&mut b);
  b.extend_from_slice(value);
  for c in children {
    pad4(&mut b);
    b.extend_from_slice(c);
  }
  let value_length = if text { value.len() / 2 } else { value.len() };
  let length = b.len() as u16;
  b[0..2].copy_from_slice(&length.to_le_bytes());
  b[2..4].copy_from_slice(&(value_length as u16).to_le_bytes());
  b[4..6].copy_from_slice(&u16::from(text).to_le_bytes());
  b
}

/// The program's version details.
pub fn version_info(identity: &Identity) -> Vec<u8> {
  let [a, b, c, d] = identity.version_numbers().map(u32::from);
  let mut fixed = Vec::new();
  for v in [
    0xFEEF_04BD,
    0x0001_0000,
    (a << 16) | b,
    (c << 16) | d,
    (a << 16) | b,
    (c << 16) | d,
    0x3F,
    0,
    // Windows NT, an application.
    0x0004_0004,
    1,
    0,
    0,
    0,
  ] {
    fixed.extend_from_slice(&u32::to_le_bytes(v));
  }
  let exe = format!("{}.exe", identity.program);
  let strings: Vec<Vec<u8>> = [
    ("CompanyName", identity.publisher.as_str()),
    ("FileDescription", identity.name.as_str()),
    ("FileVersion", identity.version.as_str()),
    ("InternalName", identity.program.as_str()),
    ("OriginalFilename", exe.as_str()),
    ("ProductName", identity.name.as_str()),
    ("ProductVersion", identity.version.as_str()),
  ]
  .iter()
  .map(|(k, v)| node(k, &utf16z(v), true, &[]))
  .collect();
  let table = node("040904B0", &[], true, &strings);
  let string_info = node("StringFileInfo", &[], true, &[table]);
  let translation: Vec<u8> = [0x0409u16, 0x04B0]
    .iter()
    .flat_map(|v| v.to_le_bytes())
    .collect();
  let var = node("Translation", &translation, false, &[]);
  let var_info = node("VarFileInfo", &[], true, &[var]);
  node("VS_VERSION_INFO", &fixed, false, &[string_info, var_info])
}

/// The program's manifest: per-monitor DPI awareness, UTF-8 as its code
/// page, long paths, common controls 6, and Windows 10 and 11.
pub fn manifest(identity: &Identity) -> String {
  let [a, b, c, d] = identity.version_numbers();
  format!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <assemblyIdentity type="win32" name="{id}" version="{a}.{b}.{c}.{d}"/>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/></application>
  </compatibility>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </asmv3:windowsSettings>
  </asmv3:application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#,
    id = identity.id
  )
}

/// A resource in the program's language.
fn resource(
  kind: u16,
  name: u16,
  data: Vec<u8>,
) -> Resource {
  Resource { kind, name, language: LANGUAGE, data }
}

/// The program's resources: each its type, its name, its language and its
/// data. The icon's images, their group, the version details and the
/// manifest.
pub fn resources(
  identity: &Identity,
  picture: &icons::Picture,
) -> Vec<Resource> {
  let mut out = Vec::new();
  let images = icons::ico_images(picture);
  let mut group = vec![0, 0, 1, 0];
  group.extend_from_slice(&(images.len() as u16).to_le_bytes());
  for (i, (size, data)) in images.iter().enumerate() {
    let id = i as u16 + 1;
    out.push(resource(RT_ICON, id, data.clone()));
    let side = if *size >= 256 { 0 } else { *size as u8 };
    group.extend_from_slice(&[side, side, 0, 0]);
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&32u16.to_le_bytes());
    group.extend_from_slice(&(data.len() as u32).to_le_bytes());
    group.extend_from_slice(&id.to_le_bytes());
  }
  out.push(resource(RT_GROUP_ICON, 1, group));
  out.push(resource(RT_VERSION, 1, version_info(identity)));
  out.push(resource(RT_MANIFEST, 1, manifest(identity).into_bytes()));
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  fn identity() -> Identity {
    Identity {
      package: "board".into(),
      program: "board".into(),
      name: "Board Editor".into(),
      id: "com.example.board".into(),
      publisher: "Example".into(),
      version: "1.2.3".into(),
      description: String::new(),
      icon: None,
      file_types: Vec::new(),
      folder: Default::default(),
    }
  }

  #[test]
  fn the_version_details_hold_the_fixed_part_and_the_strings() {
    let v = version_info(&identity());
    // wLength is the whole node.
    assert_eq!(u16::from_le_bytes([v[0], v[1]]) as usize, v.len());
    // VS_FIXEDFILEINFO's signature, after the header and key, aligned.
    let key_end = 6 + "VS_VERSION_INFO".len() * 2 + 2;
    let fixed = key_end.div_ceil(4) * 4;
    assert_eq!(&v[fixed..fixed + 4], &0xFEEF_04BDu32.to_le_bytes());
    // File version 1.2.3.0.
    assert_eq!(&v[fixed + 8..fixed + 16], &[2, 0, 1, 0, 0, 0, 3, 0]);
    let text: Vec<u16> = v
      .chunks(2)
      .map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)]))
      .collect();
    let all = String::from_utf16_lossy(&text);
    assert!(
      all.contains("Board Editor")
        && all.contains("Example")
        && all.contains("board.exe")
    );
  }

  #[test]
  fn every_resource_is_given_and_the_icons_are_grouped() {
    let picture = icons::load(None).unwrap();
    let r = resources(&identity(), &picture);
    let kinds: Vec<u16> = r.iter().map(|x| x.kind).collect();
    assert_eq!(
      kinds.iter().filter(|k| **k == RT_ICON).count(),
      icons::ICO_SIZES.len()
    );
    assert!(
      kinds.contains(&RT_GROUP_ICON)
        && kinds.contains(&RT_VERSION)
        && kinds.contains(&RT_MANIFEST)
    );
    let manifest = String::from_utf8(
      r.iter()
        .find(|x| x.kind == RT_MANIFEST)
        .unwrap()
        .data
        .clone(),
    )
    .unwrap();
    assert!(
      manifest.contains("PerMonitorV2")
        && manifest.contains("com.example.board")
    );
  }
}
