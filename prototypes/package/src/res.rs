//! A Windows `.res` file written by Dovetail's own code (M27 plan, step
//! 6): the program's icon, its version details and its manifest. The
//! linker takes it as it is.

use crate::icons;
use crate::identity::Identity;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const RT_MANIFEST: u16 = 24;
/// US English, the language the resources are given in.
const LANGUAGE: u16 = 0x0409;

fn pad4(b: &mut Vec<u8>) {
  while !b.len().is_multiple_of(4) {
    b.push(0);
  }
}

/// One resource: its type and name as numbers, and its data.
fn resource(
  out: &mut Vec<u8>,
  kind: u16,
  name: u16,
  data: &[u8],
) {
  out.extend_from_slice(&(data.len() as u32).to_le_bytes());
  out.extend_from_slice(&32u32.to_le_bytes());
  out.extend_from_slice(&[0xFF, 0xFF]);
  out.extend_from_slice(&kind.to_le_bytes());
  out.extend_from_slice(&[0xFF, 0xFF]);
  out.extend_from_slice(&name.to_le_bytes());
  out.extend_from_slice(&0u32.to_le_bytes());
  // Movable, pure and discardable.
  out.extend_from_slice(&0x1030u16.to_le_bytes());
  out.extend_from_slice(&LANGUAGE.to_le_bytes());
  out.extend_from_slice(&0u32.to_le_bytes());
  out.extend_from_slice(&0u32.to_le_bytes());
  out.extend_from_slice(data);
  pad4(out);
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

/// The program's resources: each its type, its name, its language and its
/// data. The icon's images, their group, the version details and the
/// manifest.
pub fn resources(
  identity: &Identity,
  icon: &dovetail_image::Icon,
) -> Vec<(u16, u16, u16, Vec<u8>)> {
  let mut out = Vec::new();
  let images = icons::ico_images(icon);
  let mut group = vec![0, 0, 1, 0];
  group.extend_from_slice(&(images.len() as u16).to_le_bytes());
  for (i, (size, data)) in images.iter().enumerate() {
    let id = i as u16 + 1;
    out.push((RT_ICON, id, LANGUAGE, data.clone()));
    let side = if *size >= 256 { 0 } else { *size as u8 };
    group.extend_from_slice(&[side, side, 0, 0]);
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&32u16.to_le_bytes());
    group.extend_from_slice(&(data.len() as u32).to_le_bytes());
    group.extend_from_slice(&id.to_le_bytes());
  }
  out.push((RT_GROUP_ICON, 1, LANGUAGE, group));
  out.push((RT_VERSION, 1, LANGUAGE, version_info(identity)));
  out.push((RT_MANIFEST, 1, LANGUAGE, manifest(identity).into_bytes()));
  out
}

/// The whole `.res` file, which the MSVC linker takes as it is.
pub fn res_file(
  identity: &Identity,
  icon: &dovetail_image::Icon,
) -> Vec<u8> {
  let mut out = Vec::new();
  // The empty resource every .res file starts with.
  out.extend_from_slice(&0u32.to_le_bytes());
  out.extend_from_slice(&32u32.to_le_bytes());
  out.extend_from_slice(&[0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]);
  out.extend_from_slice(&[0; 16]);
  for (kind, name, _, data) in resources(identity, icon) {
    resource(&mut out, kind, name, &data);
  }
  out
}
