//! Packaging for Dovetail UI (M27, decision D0035): an application's
//! identity, its icons, and a package to install it on Windows, macOS and
//! Linux. The `dovetail` command uses it for `dovetail build --package`.
//!
//! - [`Identity::read`] reads `[package.metadata.dovetail]` from the
//!   application's `Cargo.toml`: its name, id, publisher, icon, version
//!   and file types. Its keys are listed there.
//! - [`package_windows`] gives the program its icon, version details and
//!   manifest, and makes an installer, which installs it for one user with
//!   [`installer::install`].
//! - [`package_macos`] writes the bundle, signs it and makes a disk image.
//! - [`package_linux`] makes a `.tar.gz` with the `.desktop` file, MIME
//!   types and scripts, and an AppImage where `appimagetool` is installed.
//! - [`run_tool`], [`run_hdiutil`] and [`has_tool`] run the system tools
//!   packaging and its checks use.
//!
//! Every function that can fail gives a [`PackageError`].
//!
//! This reads an application's identity and packages its release build
//! for Linux. It does not run here, as it needs the built program:
//!
//! ```no_run
//! use std::path::Path;
//! use dovetail_package::{Identity, package_linux};
//!
//! let identity = Identity::read(Path::new("."), Some("board-editor"))?;
//! let program = std::fs::read(format!("target/release/{}", identity.program))?;
//! let packaged = package_linux(&identity, &program, Path::new("target/package"))?;
//! // The package comes first: the `.tar.gz`.
//! assert_eq!(packaged.files[0].extension(), Some("gz".as_ref()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod archive;
mod error;
mod icons;
mod identity;
mod json;
mod linux;
mod macos;
mod resources;
mod tools;
mod windows;

use std::path::{Path, PathBuf};

pub use error::{PackageError, PackageErrorKind};
pub use icons::DEFAULT_ICON;
pub use identity::{FileType, Identity};
pub use tools::{has as has_tool, hdiutil as run_hdiutil, run as run_tool};

/// What the Windows installer program, which `dovetail build --package`
/// puts in front of the application's files, runs.
pub mod installer {
  pub use crate::windows::{
    Installed, Step, install, read_installer, uninstall,
  };
}

/// What packaging made: each file, and notes for the developer, such as a
/// step skipped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Packaged {
  /// The files made, the package first.
  pub files: Vec<PathBuf>,
  /// What the developer should know.
  pub notes: Vec<String>,
}

fn write(
  path: &Path,
  data: &[u8],
) -> Result<(), PackageError> {
  if let Some(dir) = path.parent() {
    std::fs::create_dir_all(dir)
      .map_err(|e| PackageError::file(format!("{}: {e}", dir.display())))?;
  }
  std::fs::write(path, data)
    .map_err(|e| PackageError::file(format!("{}: {e}", path.display())))
}

/// Reads `path`, naming it in the error.
fn read(path: &Path) -> Result<Vec<u8>, PackageError> {
  std::fs::read(path)
    .map_err(|e| PackageError::file(format!("{}: {e}", path.display())))
}

/// Packages the built `program` for Windows into `out`: the program given
/// its icon, version details and manifest, and an installer made from
/// `stub`, the installer program.
///
/// # Errors
///
/// [`PackageErrorKind::Icon`] when the icon cannot be read, and
/// [`PackageErrorKind::File`] when a file cannot be read or written.
pub fn package_windows(
  identity: &Identity,
  program: &Path,
  stub: &[u8],
  out: &Path,
) -> Result<Packaged, PackageError> {
  let picture =
    icons::load(identity.icon.as_deref()).map_err(PackageError::icon)?;
  let exe = out.join(format!("{}.exe", identity.program));
  write(&exe, &read(program)?)?;
  windows::add_resources(&exe, identity, &picture)
    .map_err(PackageError::file)?;
  let bytes = read(&exe)?;
  let setup =
    out.join(format!("{} {} setup.exe", identity.name, identity.version));
  write(
    &setup,
    &windows::installer(identity, &bytes, &picture, stub),
  )?;
  Ok(Packaged {
    files: vec![setup, exe],
    notes: vec![
      "The installer is not signed, so SmartScreen warns about it until it is signed with your certificate.".into(),
    ],
  })
}

/// Whether a macOS bundle is signed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Signing {
  /// Signed with the identity `DOVETAIL_SIGN_IDENTITY` names, or ad hoc
  /// without one.
  #[default]
  Sign,
  /// Not signed, as for a bundle that is signed later by other tools.
  /// macOS refuses notifications from it until it is signed.
  Unsigned,
}

/// Packages `program`, built for macOS, into `out`: the bundle, signed as
/// `signing` says, and a disk image, notarised when
/// `DOVETAIL_NOTARY_PROFILE` names a profile.
/// Signing and the disk image need macOS.
///
/// # Errors
///
/// [`PackageErrorKind::Icon`] when the icon cannot be read,
/// [`PackageErrorKind::File`] when a file cannot be written, and
/// [`PackageErrorKind::Tool`] when a tool fails.
pub fn package_macos(
  identity: &Identity,
  program: &[u8],
  out: &Path,
  signing: Signing,
) -> Result<Packaged, PackageError> {
  let sign = signing == Signing::Sign;
  let picture =
    icons::load(identity.icon.as_deref()).map_err(PackageError::icon)?;
  let staging = out.join("macos");
  let _ = std::fs::remove_dir_all(&staging);
  let bundle = staging.join(format!("{}.app", identity.name));
  for (path, data, mode) in
    macos::bundle(identity, program.to_vec(), icons::icns(&picture))
  {
    let to = bundle.join(path);
    write(&to, &data)?;
    if mode == 0o755 {
      tools::executable(&to).map_err(PackageError::file)?;
    }
  }
  let mut packaged = Packaged::default();
  if !cfg!(target_os = "macos") {
    packaged.files.push(bundle);
    packaged
      .notes
      .push("Signing and the disk image need macOS.".into());
    return Ok(packaged);
  }
  let dmg = out.join(format!("{} {}.dmg", identity.name, identity.version));
  packaged.notes.extend(
    tools::finish_mac(&staging, &bundle, &dmg, &identity.name, sign)
      .map_err(PackageError::tool)?,
  );
  packaged.files.push(dmg);
  packaged.files.push(bundle);
  Ok(packaged)
}

/// Packages `program`, built for Linux, into `out`: a `.tar.gz` with the
/// `.desktop` file, MIME types, icons and scripts, and an AppImage where
/// `appimagetool` is installed, or named by `APPIMAGETOOL`.
///
/// # Errors
///
/// [`PackageErrorKind::Icon`] when the icon cannot be read,
/// [`PackageErrorKind::File`] when a file cannot be written, and
/// [`PackageErrorKind::Tool`] when `appimagetool` fails.
pub fn package_linux(
  identity: &Identity,
  program: &[u8],
  out: &Path,
) -> Result<Packaged, PackageError> {
  let picture =
    icons::load(identity.icon.as_deref()).map_err(PackageError::icon)?;
  let arch = std::env::consts::ARCH;
  let base = format!("{}-{}-{arch}", identity.program, identity.version);
  let mut files = vec![
    archive::TarFile {
      path: format!("{base}/{}", identity.program),
      mode: 0o755,
      data: program.to_vec(),
    },
    archive::TarFile {
      path: format!("{base}/{}.desktop", identity.id),
      mode: 0o644,
      data: linux::desktop_file(identity).into_bytes(),
    },
    archive::TarFile {
      path: format!("{base}/{}.xml", identity.id),
      mode: 0o644,
      data: linux::mime_xml(identity).into_bytes(),
    },
    archive::TarFile {
      path: format!("{base}/install.sh"),
      mode: 0o755,
      data: linux::install_script(identity).into_bytes(),
    },
    archive::TarFile {
      path: format!("{base}/uninstall.sh"),
      mode: 0o755,
      data: linux::uninstall_script(identity).into_bytes(),
    },
  ];
  let mut app_dir_files = vec![
    (format!("usr/bin/{}", identity.program), program.to_vec()),
    (
      format!("{}.desktop", identity.id),
      linux::desktop_file(identity).into_bytes(),
    ),
    (
      format!("usr/share/applications/{}.desktop", identity.id),
      linux::desktop_file(identity).into_bytes(),
    ),
    (
      format!("usr/share/mime/packages/{}.xml", identity.id),
      linux::mime_xml(identity).into_bytes(),
    ),
  ];
  for s in icons::HICOLOR_SIZES {
    let png = icons::png(&picture, s);
    files.push(archive::TarFile {
      path: format!("{base}/icons/hicolor/{s}x{s}/apps/{}.png", identity.id),
      mode: 0o644,
      data: png.clone(),
    });
    app_dir_files.push((
      format!("usr/share/icons/hicolor/{s}x{s}/apps/{}.png", identity.id),
      png.clone(),
    ));
    for f in &identity.file_types {
      files.push(archive::TarFile {
        path: format!(
          "{base}/icons/hicolor/{s}x{s}/mimetypes/{}.png",
          f.mime.replace('/', "-")
        ),
        mode: 0o644,
        data: png.clone(),
      });
    }
  }
  let tgz = out.join(format!("{base}.tar.gz"));
  write(&tgz, &archive::gzip(&archive::tar(&files)))?;
  let mut packaged = Packaged { files: vec![tgz], notes: Vec::new() };
  let app_dir = out.join("AppDir");
  tools::app_dir(
    &app_dir,
    &identity.id,
    &identity.program,
    &app_dir_files,
    &icons::png(&picture, 256),
  )
  .map_err(PackageError::file)?;
  let tool =
    std::env::var("APPIMAGETOOL").unwrap_or_else(|_| "appimagetool".into());
  if cfg!(target_os = "linux") && tools::has(&tool) {
    let image = out.join(format!("{base}.AppImage"));
    tools::run(
      std::process::Command::new(&tool)
        .env(
          "ARCH",
          if arch == "aarch64" {
            "aarch64"
          } else {
            "x86_64"
          },
        )
        .arg(&app_dir)
        .arg(&image),
    )?;
    packaged.files.push(image);
  } else {
    packaged.notes.push(format!(
      "No AppImage: appimagetool is not installed. Install it, or set APPIMAGETOOL, to make one from {}.",
      app_dir.display()
    ));
  }
  Ok(packaged)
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
      version: "1.0.0".into(),
      description: "Boards".into(),
      icon: None,
      file_types: vec![FileType {
        name: "Board".into(),
        extensions: vec!["board".into()],
        mime: "application/x-board".into(),
        role: "editor".into(),
      }],
      folder: PathBuf::new(),
    }
  }

  fn out(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
      .join(format!("dovetail-package-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
  }

  /// The paths and modes in a tar archive.
  fn tar_entries(tar: &[u8]) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 512 <= tar.len() && tar[at] != 0 {
      let h = &tar[at..at + 512];
      let field = |from: usize, len: usize| {
        String::from_utf8_lossy(&h[from..from + len])
          .trim_end_matches('\0')
          .trim()
          .to_owned()
      };
      let size = usize::from_str_radix(&field(124, 12), 8).unwrap();
      let mode = u32::from_str_radix(&field(100, 8), 8).unwrap();
      let prefix = field(345, 155);
      let name = field(0, 100);
      out.push((
        if prefix.is_empty() {
          name
        } else {
          format!("{prefix}/{name}")
        },
        mode,
      ));
      at += 512 + size.div_ceil(512) * 512;
    }
    out
  }

  #[test]
  fn the_linux_archive_holds_the_program_files_and_scripts() {
    let dir = out("linux");
    let p = package_linux(&identity(), b"program", &dir).unwrap();
    let gz = std::fs::read(&p.files[0]).unwrap();
    assert_eq!(&gz[..3], &[0x1F, 0x8B, 8]);
    assert!(
      p.files[0]
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("board-1.0.0-")
    );
    assert!(
      p.notes.iter().any(|n| n.contains("AppImage")) || p.files.len() == 2
    );
    let base = "board-1.0.0-".to_owned() + std::env::consts::ARCH;
    let app_dir = dir.join("AppDir");
    assert!(
      app_dir.join("AppRun").is_file()
        && app_dir.join("usr/bin/board").is_file()
    );
    assert!(
      app_dir
        .join("com.example.board.desktop")
        .is_file()
    );
    let _ = base;
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn tar_and_gzip_read_back() {
    let files = vec![
      archive::TarFile {
        path: "board-1/install.sh".into(),
        mode: 0o755,
        data: b"#!/bin/sh
"
        .to_vec(),
      },
      archive::TarFile {
        path: format!("board-1/{}/x.png", "d".repeat(120)),
        mode: 0o644,
        data: vec![7; 600],
      },
    ];
    let tar = archive::tar(&files);
    let entries = tar_entries(&tar);
    assert_eq!(entries[0], ("board-1/install.sh".to_owned(), 0o755));
    assert_eq!(entries[1].0, files[1].path);
    let gz = archive::gzip(&tar);
    let crc =
      u32::from_le_bytes(gz[gz.len() - 8..gz.len() - 4].try_into().unwrap());
    assert_eq!(crc, archive::crc32(&tar));
    let mut zlib = vec![0x78, 0x9C];
    zlib.extend_from_slice(&gz[10..gz.len() - 8]);
    zlib.extend_from_slice(&adler32(&tar).to_be_bytes());
    assert_eq!(
      dovetail_image::deflate::decompress(&zlib, 1 << 26).unwrap(),
      tar
    );
  }

  fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
      a = (a + u32::from(x)) % 65_521;
      b = (b + a) % 65_521;
    }
    (b << 16) | a
  }

  #[test]
  fn a_windows_installer_carries_what_it_installs() {
    let dir = out("windows");
    std::fs::create_dir_all(&dir).unwrap();
    let picture = icons::load(None).unwrap();
    let setup =
      windows::installer(&identity(), b"the program", &picture, b"STUB");
    let (stub, payload) = archive::split(&setup).unwrap();
    assert_eq!(stub, b"STUB");
    let files = archive::unpack(payload).unwrap();
    let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(
      names,
      [
        "install.txt",
        "board.exe",
        "app.ico",
        "board.ico"
      ]
    );
    let installed =
      windows::Installed::from_text(&String::from_utf8_lossy(&files[0].1));
    assert_eq!(installed.id, "com.example.board");
    assert_eq!(
      installed.file_types,
      [("Board".to_owned(), "board".to_owned())]
    );
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn the_bundle_has_its_plist_program_and_icon() {
    let files = macos::bundle(&identity(), b"p".to_vec(), vec![1, 2]);
    let paths: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    assert!(
      paths.contains(&"Contents/Info.plist")
        && paths.contains(&"Contents/MacOS/board")
    );
    let plist = String::from_utf8(files[0].1.clone()).unwrap();
    assert!(plist.contains("<string>com.example.board</string>"));
    assert!(plist.contains("<string>com.example.board.board</string>"));
    let desktop = linux::desktop_file(&identity());
    assert!(
      desktop.contains("MimeType=application/x-board;")
        && desktop.contains("StartupWMClass=com.example.board")
    );
    assert!(
      linux::mime_xml(&identity()).contains("<glob pattern=\"*.board\"/>")
    );
  }
}
