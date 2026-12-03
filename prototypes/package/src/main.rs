//! M27 prototype: packages `example-documents` from its identity in
//! `[package.metadata.dovetail]`. Its report is
//! `docs/architecture/package-prototype.md`.
//!
//! - With no arguments: reads the identity, makes the icons and the
//!   Windows resources, builds the example with them, builds the
//!   installer, and writes a macOS bundle's files and a Linux archive, in
//!   `target/package-prototype`. On macOS the bundle gets the real
//!   program, is signed and goes in a disk image; on Linux the archive gets
//!   the real program, an AppImage is made where `appimagetool` is
//!   installed, and the archive is installed into a temporary home and
//!   taken away again.
//! - `--check` then installs the example for this user, checks what was
//!   installed, runs the installed copy's self-test, scans the installer
//!   with Windows Defender, and uninstalls it, checking that everything
//!   went. Windows only.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use package::{archive, finish, icons, identity, install, linux, macos, res};

/// The example's manifest, as a program reads its own at run time.
const MANIFEST: &str = include_str!("../../../examples/documents/Cargo.toml");

fn cargo() -> Command {
  Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

fn run(c: &mut Command) -> Result<String, String> {
  let out = c.output().map_err(|e| format!("{c:?}: {e}"))?;
  if out.status.success() {
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
  } else {
    Err(format!(
      "{c:?} failed:\n{}{}",
      String::from_utf8_lossy(&out.stdout),
      String::from_utf8_lossy(&out.stderr)
    ))
  }
}

fn powershell(script: &str) -> Result<String, String> {
  run(Command::new("powershell").args(["-NoProfile", "-Command", script]))
    .map(|s| s.trim().to_owned())
}

/// The version details and the icon's colour at a pixel inside its
/// rounded square, as Windows reads them from a program.
fn read_back(exe: &Path) -> Result<String, String> {
  let p = exe.display();
  powershell(&format!(
    "Add-Type -AssemblyName System.Drawing; $v=(Get-Item '{p}').VersionInfo; \
     $i=[System.Drawing.Icon]::ExtractAssociatedIcon('{p}').ToBitmap(); $c=$i.GetPixel(4,16); \
     \"$($v.ProductName) | $($v.CompanyName) | $($v.FileVersion) | icon $($i.Width)px, pixel $($c.R),$($c.G),$($c.B)\""
  ))
}

fn has_manifest(exe: &Path) -> bool {
  std::fs::read(exe).is_ok_and(|b| b.windows(12).any(|w| w == b"PerMonitorV2"))
}

fn kb(n: usize) -> String {
  format!("{:.0} KB", n as f64 / 1024.0)
}

fn step(
  what: &str,
  start: Instant,
) {
  println!("  {what} ({:.1?})", start.elapsed());
}

fn main() -> ExitCode {
  match package_all() {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("FAILED: {e}");
      ExitCode::FAILURE
    },
  }
}

fn package_all() -> Result<(), String> {
  let check = std::env::args().any(|a| a == "--check");
  let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    .join("../..")
    .canonicalize()
    .map_err(|e| e.to_string())?;
  let root = PathBuf::from(
    root
      .display()
      .to_string()
      .trim_start_matches(r"\\?\"),
  );
  let out = root.join("target/package-prototype");
  std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;

  println!("Identity");
  let t = Instant::now();
  let id = identity::read(&root, "example-documents")?;
  step(
    &format!(
      "read through cargo metadata: {} ({}), version {}, program {}",
      id.name, id.id, id.version, id.program
    ),
    t,
  );
  let t = Instant::now();
  let at_run_time = identity::name_and_id(MANIFEST);
  step(
    &format!("read at run time from the manifest's text: {at_run_time:?}"),
    t,
  );
  if at_run_time != Some((id.name.clone(), id.id.clone())) {
    return Err("the run-time identity differs".into());
  }
  println!("  activator class: {}", id.activator());

  println!("Icons");
  let t = Instant::now();
  let icon = icons::load(&id.icon)?;
  let ico = icons::ico(&icon);
  let icns = icons::icns(&icon);
  std::fs::write(out.join("app.ico"), &ico).map_err(|e| e.to_string())?;
  std::fs::write(out.join("app.icns"), &icns).map_err(|e| e.to_string())?;
  std::fs::write(out.join("app-256.png"), icons::png(&icon, 256))
    .map_err(|e| e.to_string())?;
  step(
    &format!(
      ".ico {} with 6 sizes, .icns {} with 10",
      kb(ico.len()),
      kb(icns.len())
    ),
    t,
  );

  println!("Windows resources");
  let t = Instant::now();
  let res_file = res::res_file(&id, &icon);
  let res_path = out.join("app.res");
  std::fs::write(&res_path, &res_file).map_err(|e| e.to_string())?;
  step(&format!("app.res, {}", kb(res_file.len())), t);
  let link = format!("link-arg={}", res_path.display());
  if cfg!(windows) {
    let t = Instant::now();
    run(cargo().current_dir(&root).args([
      "rustc",
      "--release",
      "-p",
      "example-documents",
      "--bin",
      &id.program,
      "--",
      "-C",
      &link,
    ]))?;
    step(
      "example-documents built with `cargo rustc ... -C link-arg=app.res` (MSVC)",
      t,
    );
    let exe = root
      .join("target/release")
      .join(format!("{}.exe", id.program));
    println!(
      "  read back: {}; manifest {}",
      read_back(&exe)?,
      if has_manifest(&exe) {
        "present"
      } else {
        "MISSING"
      }
    );
    for (name, toolchain, dir) in [
      ("MSVC", None, "target/package-prototype/msvc"),
      (
        "GNU",
        Some("+1.94.0-x86_64-pc-windows-gnu"),
        "target/package-prototype/gnu",
      ),
    ] {
      let t = Instant::now();
      let mut c = cargo();
      if let Some(tc) = toolchain {
        c = Command::new("cargo");
        c.arg(tc);
      }
      c.current_dir(&root).args([
        "rustc",
        "--release",
        "-p",
        "prototype-package-probe",
        "--target-dir",
        dir,
        "--",
        "-C",
        &link,
      ]);
      match run(&mut c) {
        Ok(_) => {
          let probe = root
            .join(dir)
            .join("release/prototype-package-probe.exe");
          step(
            &format!(
              "probe with {name}: {}; manifest {}",
              read_back(&probe)?,
              if has_manifest(&probe) {
                "present"
              } else {
                "MISSING"
              }
            ),
            t,
          );
        },
        Err(e) => {
          let why = e
            .lines()
            .find(|l| l.contains("not recognized") || l.contains("error:"))
            .unwrap_or("")
            .trim()
            .to_owned();
          step(
            &format!("probe with {name}, linking app.res: FAILED: {why}"),
            t,
          );
        },
      }
    }
    // Built with no resources, then given them afterwards.
    let t = Instant::now();
    let mut c = Command::new("cargo");
    c.current_dir(&root).args([
      "+1.94.0-x86_64-pc-windows-gnu",
      "build",
      "--release",
      "-p",
      "prototype-package-probe",
      "--target-dir",
      "target/package-prototype/gnu-after",
    ]);
    match run(&mut c) {
      Ok(_) => {
        let probe = root.join("target/package-prototype/gnu-after/release/prototype-package-probe.exe");
        let list: Vec<dovetail_desktop::install::Resource> =
          res::resources(&id, &icon)
            .into_iter()
            .map(|(kind, name, language, data)| {
              dovetail_desktop::install::Resource { kind, name, language, data }
            })
            .collect();
        dovetail_desktop::prototype_package::update_resources(&probe, &list)
          .map_err(|e| e.to_string())?;
        let ran = run(&mut Command::new(&probe))
          .map(|o| o.trim().to_owned())
          .unwrap_or_else(|e| e);
        step(
          &format!(
            "probe with GNU, resources written afterwards: {}; manifest {}; it runs: {ran}",
            read_back(&probe)?,
            if has_manifest(&probe) {
              "present"
            } else {
              "MISSING"
            }
          ),
          t,
        );
      },
      Err(e) => step(
        &format!(
          "probe with GNU FAILED to build: {}",
          e.lines().last().unwrap_or("")
        ),
        t,
      ),
    }

    println!("Windows installer");
    let t = Instant::now();
    run(cargo().current_dir(&root).args([
      "build",
      "--release",
      "-p",
      "prototype-package",
      "--bin",
      "installer",
    ]))?;
    let stub = std::fs::read(root.join("target/release/installer.exe"))
      .map_err(|e| e.to_string())?;
    let app = install::Installed {
      name: id.name.clone(),
      id: id.id.clone(),
      publisher: id.publisher.clone(),
      version: id.version.clone(),
      program: format!("{}.exe", id.program),
      activator: id.activator(),
      file_types: id
        .file_types
        .iter()
        .flat_map(|f| {
          f.extensions
            .iter()
            .map(|e| (f.name.clone(), e.clone()))
        })
        .collect(),
    };
    let mut files = vec![
      ("install.txt".to_owned(), app.to_text().into_bytes()),
      (
        app.program.clone(),
        std::fs::read(&exe).map_err(|e| e.to_string())?,
      ),
      ("app.ico".to_owned(), ico.clone()),
    ];
    for (_, ext) in &app.file_types {
      files.push((format!("{ext}.ico"), ico.clone()));
    }
    let raw: usize = files.iter().map(|f| f.1.len()).sum();
    let payload = archive::payload(&files);
    let setup = out.join(format!("{} setup.exe", id.name));
    let installer = archive::installer(&stub, &payload);
    std::fs::write(&setup, &installer).map_err(|e| e.to_string())?;
    step(
      &format!(
        "{}: stub {}, payload {} from {}, whole {}",
        setup.display(),
        kb(stub.len()),
        kb(payload.len()),
        kb(raw),
        kb(installer.len())
      ),
      t,
    );

    if check {
      check_install(&setup, &app)?;
    }
  }

  println!("macOS bundle");
  let t = Instant::now();
  let staging = out.join("macos");
  let bundle = staging.join(format!("{}.app", id.name));
  let _ = std::fs::remove_dir_all(&staging);
  let (mac_program, built) = if cfg!(target_os = "macos") {
    finish::build_program(&root, &id.package, &id.program, &out)?
  } else {
    (
      b"(the program, built on macOS)".to_vec(),
      "a placeholder: not on macOS".to_owned(),
    )
  };
  for (path, data, mode) in macos::bundle(&id, mac_program, icns.clone()) {
    let to = bundle.join(path);
    std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&to, data).map_err(|e| e.to_string())?;
    if mode == 0o755 {
      finish::executable(&to)?;
    }
  }
  step(&format!("{}, its program {built}", bundle.display()), t);
  let plist = bundle.join("Contents/Info.plist");
  println!("  Info.plist read back: {}", finish::run(finish::python().args(["-c", "import plistlib,sys; p=plistlib.load(open(sys.argv[1],'rb')); print(p['CFBundleIdentifier'], p['CFBundleDocumentTypes'][0]['CFBundleTypeName'], p['UTExportedTypeDeclarations'][0]['UTTypeTagSpecification'])"]).arg(&plist)).map_or_else(|e| format!("not read: {}", e.lines().last().unwrap_or("")), |o| o.trim().to_owned()));
  if cfg!(target_os = "macos") {
    let t = Instant::now();
    let dmg = out.join(format!("{}.dmg", id.name));
    for d in finish::finish_mac(&staging, &bundle, &dmg, &id.name)? {
      println!("  {d}");
    }
    step("the bundle finished", t);
  }

  println!("Linux archive");
  let t = Instant::now();
  let (linux_program, built) = if cfg!(target_os = "linux") {
    finish::build_program(&root, &id.package, &id.program, &out)?
  } else {
    (
      b"(the program, built on Linux)".to_vec(),
      "a placeholder: not on Linux".to_owned(),
    )
  };
  let base = format!("{}-{}-x86_64", id.program, id.version);
  let mut files = vec![
    archive::TarFile {
      path: format!("{base}/{}", id.program),
      mode: 0o755,
      data: linux_program.clone(),
    },
    archive::TarFile {
      path: format!("{base}/{}.desktop", id.id),
      mode: 0o644,
      data: linux::desktop_file(&id).into_bytes(),
    },
    archive::TarFile {
      path: format!("{base}/{}.xml", id.id),
      mode: 0o644,
      data: linux::mime_xml(&id).into_bytes(),
    },
    archive::TarFile {
      path: format!("{base}/install.sh"),
      mode: 0o755,
      data: linux::install_script(&id).into_bytes(),
    },
    archive::TarFile {
      path: format!("{base}/uninstall.sh"),
      mode: 0o755,
      data: linux::uninstall_script(&id).into_bytes(),
    },
  ];
  let mut app_dir_files = vec![
    (format!("usr/bin/{}", id.program), linux_program),
    (
      format!("{}.desktop", id.id),
      linux::desktop_file(&id).into_bytes(),
    ),
    (
      format!("usr/share/applications/{}.desktop", id.id),
      linux::desktop_file(&id).into_bytes(),
    ),
    (
      format!("usr/share/mime/packages/{}.xml", id.id),
      linux::mime_xml(&id).into_bytes(),
    ),
  ];
  for s in icons::HICOLOR_SIZES {
    let png = icons::png(&icon, s);
    files.push(archive::TarFile {
      path: format!("{base}/icons/hicolor/{s}x{s}/apps/{}.png", id.id),
      mode: 0o644,
      data: png.clone(),
    });
    app_dir_files.push((
      format!("usr/share/icons/hicolor/{s}x{s}/apps/{}.png", id.id),
      png.clone(),
    ));
    for f in &id.file_types {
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
  let tar = archive::tar(&files);
  let gz = archive::gzip(&tar);
  let tgz = out.join(format!("{base}.tar.gz"));
  std::fs::write(&tgz, &gz).map_err(|e| e.to_string())?;
  step(
    &format!(
      "{}: {} files, tar {}, gzip {}; its program {built}",
      tgz.display(),
      files.len(),
      kb(tar.len()),
      kb(gz.len())
    ),
    t,
  );
  println!("  read back with Python's tarfile: {}", finish::run(finish::python().args(["-c", "import tarfile,sys; t=tarfile.open(sys.argv[1]); m=t.getmembers(); print(len(m), 'files;', oct(t.getmember(m[3].name).mode), m[3].name)"]).arg(&tgz)).map_or_else(|e| format!("not read: {}", e.lines().last().unwrap_or("")), |o| o.trim().to_owned()));

  let t = Instant::now();
  let app_dir = out.join("linux/AppDir");
  finish::app_dir(
    &app_dir,
    &id.id,
    &id.program,
    &app_dir_files,
    &icons::png(&icon, 256),
  )?;
  let tool =
    std::env::var("APPIMAGETOOL").unwrap_or_else(|_| "appimagetool".into());
  if cfg!(target_os = "linux") && finish::has(&tool) {
    let image =
      out.join(format!("{}-{}-x86_64.AppImage", id.program, id.version));
    finish::run(
      Command::new(&tool)
        .env("ARCH", "x86_64")
        .arg(&app_dir)
        .arg(&image),
    )?;
    let size = std::fs::metadata(&image)
      .map(|m| m.len())
      .unwrap_or(0);
    step(
      &format!("{}: {} KB, made by {tool}", image.display(), size / 1024),
      t,
    );
  } else {
    step(
      &format!(
        "{}: made; run `ARCH=x86_64 appimagetool` on it on Linux, or set APPIMAGETOOL",
        app_dir.display()
      ),
      t,
    );
  }

  if cfg!(target_os = "linux") {
    println!("Installing the archive into a temporary home");
    let t = Instant::now();
    let unpacked = out.join("linux/unpacked");
    let _ = std::fs::remove_dir_all(&unpacked);
    std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
    finish::run(
      Command::new("tar")
        .arg("xzf")
        .arg(&tgz)
        .arg("-C")
        .arg(&unpacked),
    )?;
    for line in finish::check_linux_install(
      &unpacked.join(&base),
      &out.join("linux/home"),
      &id.id,
      &id.program,
    )? {
      println!("  {line}");
    }
    step("installed and uninstalled", t);
  }
  Ok(())
}

/// Installs, checks, runs the self-test, scans and uninstalls.
fn check_install(
  setup: &Path,
  app: &install::Installed,
) -> Result<(), String> {
  println!("Installing for this user");
  let t = Instant::now();
  run(Command::new(setup).arg("--quiet"))?;
  step("the installer ran", t);
  let folder = app.folder().ok_or("no folder")?;
  let exe = folder.join(&app.program);
  let shortcut = app.shortcut().ok_or("no shortcut path")?;
  println!(
    "  files: {}; uninstaller: {}; shortcut: {}",
    exe.exists(),
    folder.join("uninstall.exe").exists(),
    shortcut.exists()
  );
  for key in app.keys() {
    let found =
      run(Command::new("reg").args(["query", &format!(r"HKCU\{key}")])).is_ok();
    println!("  HKCU\\{key}: {}", if found { "set" } else { "MISSING" });
  }
  let ext = &app.file_types[0].1;
  println!(
    "  .{ext} opens with: {}",
    powershell(&format!(
      "(Get-ItemProperty 'HKCU:\\Software\\Classes\\.{ext}').'(default)'"
    ))?
  );
  println!(
    "  the Start menu's application id for {}: {}",
    app.name,
    powershell(&format!(
      "(Get-StartApps | Where-Object Name -eq '{}').AppID",
      app.name
    ))?
  );
  println!("  installed program: {}", read_back(&exe)?);
  let t = Instant::now();
  let test = run(Command::new(&exe).arg("--self-test"));
  step(
    &format!(
      "the installed copy's self-test: {}",
      match &test {
        Ok(o) => format!("passed, {} checks", o.matches("PASS").count()),
        Err(e) => format!("FAILED {}", e.lines().last().unwrap_or("")),
      }
    ),
    t,
  );

  let defender = r"C:\Program Files\Windows Defender\MpCmdRun.exe";
  if Path::new(defender).exists() {
    for target in [setup, exe.as_path()] {
      let t = Instant::now();
      let r = Command::new(defender)
        .args([
          "-Scan",
          "-ScanType",
          "3",
          "-DisableRemediation",
          "-File",
        ])
        .arg(target)
        .output();
      let said = r
        .map(|o| {
          String::from_utf8_lossy(&o.stdout)
            .lines()
            .rfind(|l| !l.trim().is_empty())
            .unwrap_or("")
            .to_owned()
        })
        .unwrap_or_else(|e| e.to_string());
      step(
        &format!(
          "Defender on {}: {said}",
          target.file_name().unwrap().to_string_lossy()
        ),
        t,
      );
    }
  }

  println!("Uninstalling");
  let t = Instant::now();
  run(
    Command::new(folder.join("uninstall.exe")).args(["--uninstall", "--quiet"]),
  )?;
  let mut gone = false;
  for _ in 0..100 {
    if !folder.exists() {
      gone = true;
      break;
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
  }
  step(&format!("folder gone: {gone}"), t);
  let left: Vec<String> = app
    .keys()
    .into_iter()
    .filter(|k| {
      run(Command::new("reg").args(["query", &format!(r"HKCU\{k}")])).is_ok()
    })
    .collect();
  println!(
    "  keys left: {left:?}; shortcut left: {}",
    shortcut.exists()
  );
  if !gone || !left.is_empty() || shortcut.exists() {
    return Err("uninstalling left things behind".into());
  }
  Ok(())
}
