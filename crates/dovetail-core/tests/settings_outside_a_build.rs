//! M37 "Done when" item 5 (D0050): a test makes `Settings`, and reads and
//! sets values, with no component building.

use dovetail_core::Settings;

#[test]
fn settings_are_made_read_and_set_with_no_component_building() {
  let settings = Settings::new();
  assert_eq!(settings.get::<String>("theme"), None);

  settings.set("theme", "dark");
  assert_eq!(settings.get::<String>("theme").as_deref(), Some("dark"));

  let zoom = settings.setting("zoom", 1.0f32);
  assert_eq!(zoom.get(), 1.0, "the default");
  zoom.set(1.5);
  assert_eq!(zoom.get(), 1.5);
  assert!(settings.to_text().contains("zoom = 1.5"));
  zoom.reset();
  assert_eq!(zoom.get(), 1.0);
}

#[test]
fn settings_made_with_no_component_building_are_written_to_their_file() {
  let dir = std::env::temp_dir()
    .join(format!("dovetail-outside-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  let path = dir.join("settings.txt");

  let settings = Settings::new();
  assert_eq!(settings.keep_in_file(&path), Ok(()));
  settings.set("theme", "light");
  settings.flush();
  let text = std::fs::read_to_string(&path).expect("the settings file");
  assert!(text.contains("theme = light"), "{text:?}");

  let again = Settings::new();
  assert_eq!(again.keep_in_file(&path), Ok(()));
  assert_eq!(again.get::<String>("theme").as_deref(), Some("light"));
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[should_panic(expected = "state can only be made while a component builds")]
fn other_state_still_needs_a_component_building() {
  let _ = dovetail_core::create_signal(0);
}
