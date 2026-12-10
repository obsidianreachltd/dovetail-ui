# M18 — System settings and motion

| Field | Value |
|---|---|
| ID | M18 |
| Status | In progress |
| Depends on | M07, M14, M17 |
| Last updated | 2026-12-09 |

## Summary

Read the system settings that shape how an application behaves (less motion, text size, caret blink, double-click time and distance, overlay scroll bars) and follow them while it runs. Add a small animation system, driven by display frames, that respects less motion and costs nothing when nothing moves. Less motion and larger text are accessibility settings, and every control that animates uses this.

## Scope

- **In:** system settings read on each system and followed while running, with per-setting readers.
- **In:** display-paced frames, `use_animated`, `Style::offset` and `Style::opacity`; less motion respected.
- **In:** transitions in `Toggle`, `CheckBox`, `Collapsible` and theme changes; the text scale in the theme.
- **In:** an example whose self-test sets each setting.
- **Out:** physics-based motion, path animation, key-frame timelines, native looks.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Changing less motion, text scale, caret blink and double-click time on the system changes a running application, on Windows, Linux and macOS. | Partly met | Checked by hand on Linux (GNOME) and macOS; Windows still to do |
| 2 | A component that reads a setting is built again when it changes, and others are not, checked by a test. | Met | `dovetail-core/tests/settings.rs` |
| 3 | An animated value reaches its end at the time asked, within one frame, and no frames are drawn when nothing animates. | Met | `dovetail-testing/tests/animate.rs`, `frames.rs`, `windows.rs` |
| 4 | With less motion set, transitions jump to their end and animated images pause. | Met | `animate.rs`; `dovetail-controls/tests/media.rs`, `motion.rs` |
| 5 | The example's self-test checks each setting and the animations. | Met | `examples/motion --self-test`, in CI on all three systems |

## Decisions

### D0028 — System settings and animation (Accepted, 2026-11-26)

**Settings**

- **Decision:** `SystemSettings` sits beside `SystemAppearance` in `crates/dovetail-core/src/settings.rs`: `reduce_motion: bool`; `text_scale: f32` (kept between `MIN_TEXT_SCALE` 0.5 and `MAX_TEXT_SCALE` 3; not-a-number becomes 1); `caret_blink: Option<Duration>` (`None` when off); `double_click_time: Duration`; `double_click_distance: f32` in logical pixels (negative becomes 0); `overlay_scrollbars: bool`.
- **Decision:** a reader function for each (`reduce_motion()`, `text_scale()`, `caret_blink()`, `double_click_time()`, `double_click_distance()`, `overlay_scrollbars()`), and `system_settings()` for all. Each setting keeps its own readers. `set_system_settings` rebuilds only readers of settings that changed.
- **Decision:** defaults where no desktop sets them (headless tests): motion on, scale 1, 530 ms blink, 500 ms and 4 pixels for a double-click, no overlay bars.
- **Decision:** the desktop reads them whenever it reads the appearance: at start, on winit's `ThemeChanged`, and when a window comes to the front. A change while the app stays in front is seen at its next focus. Native change notifications (`WM_SETTINGCHANGE`, which winit does not pass on) wait until needed.
- **Decision:** the session is given its settings ([D0027](M20-testing-tools.md)); the desktop passes each window's session new `Settings` when they change.
- **Decision:** tests set them with `set_system_settings`, or `Options` in `TestUi`. Nothing changes the real system's settings.

**Frames**

- **Decision:** `request_frame()`, called while a component builds, asks for it to be built again next frame. A component asks again on each build and stops when done.
- **Decision:** while any frame is asked for, the desktop requests a redraw after each frame shown, paced by vsync. No requests, no frames.
- **Decision:** an animation works out its value from `now()`, not by counting frames, so it ends on time at any display rate and when frames drop.
- **Decision:** `TestUi::advance` steps at 60 frames a second of test time, firing timers in order between steps; with no frame asked for it jumps to the next timer. `TestWindows` waits for real frames.
- **Decision:** timers stay for delays (tooltips) and animated image frames.

**Animated values**

- **Decision:** `use_animated(target, transition)` gives the value to show now, easing from the shown value to a new target, asking for frames until it arrives. A new target part-way starts from the shown value with the full time again.
- **Decision:** `Transition` has a duration and a `Curve`: `Linear`, `EaseIn`, `EaseOut`, `EaseInOut` (CSS's cubic curves). `Transition::NONE` jumps.
- **Decision:** the `Animate` trait says how a value eases. Dovetail gives it for `f32`, `f64`, `Color` (in linear light, alpha multiplied in, so nothing passes through black), `Edges`, pairs, triples and arrays. Applications add their own.
- **Decision:** with less motion, every `use_animated` value jumps (it reads `reduce_motion()`). Animations that carry meaning, such as progress, should change without a transition so they still show.
- **Decision:** with less motion, an animated `Image` shows its first frame and stops; `always_play: true` overrides, for an image that is the point of the screen.
- **Decision:** controls take a `Transition` from the theme's `motion` group (short and medium).

**Opacity and offsets**

- **Decision:** `Style::offset` moves an element and its contents from where layout put it, without moving anything else, like a CSS translate. Layout applies it, so painting, hit testing, the focus ring, IME areas and accessibility bounds follow.
- **Decision:** `Style::opacity` (0 to 1) is multiplied down the tree into each box. The painter multiplies the alpha of backgrounds, borders, text, icons, images, the caret and the selection. At 0 an element is still laid out and clickable, as in CSS; hide it to stop that.
- **Consequences:** overlapping children in a see-through group show through each other (each draws at the group's opacity). Documented on `Style::opacity`.
- **Consequences:** canvases are not faded (own wgpu pass); their offset still moves them.

**Text scale**

- **Decision:** the outermost `Theme` multiplies `headline`, `title`, `body`, `body_small` and `label` by `text_scale()`, once. Every control and plain text with no size grow.
- **Decision:** a size the application sets (`Text { size: Some(24.0) }`) is not scaled; it can multiply by `text_scale()` itself.
- **Decision:** only text grows. Boxes grow to fit; fixed sizes, icons and spacing do not change.

**Overall**

- **Consequences:** settings follow the system without a restart. Animations cost nothing when still, are exact in tests, and jump ahead rather than run late after a slow frame.
- **Consequences:** a fading theme rebuilds every theme reader each frame.
- **Consequences:** `dovetail-core` still has no dependencies.
- **Consequences:** new code animates with `use_animated`, not its own timers, so less motion and tests reach it.
- **Rejected:** one reader list for all settings: a less-motion reader would rebuild on a blink change (criterion 2).
- **Rejected:** settings in the theme: the session and `Image` need them with no theme around.
- **Rejected:** the session reading settings from core: D0027 says the session is given them, which keeps it easy to test alone.
- **Rejected:** frames from 60 Hz timers: drift against vsync, too slow for 120 Hz.
- **Rejected:** counting frames: animations run late after slow frames.
- **Rejected:** offsets and opacity only in the painter: clicks, focus ring and screen readers would use the laid-out place.
- **Rejected:** drawing see-through groups to a texture: a texture per group per frame, not needed by these controls.
- **Rejected:** scaling every text size: would change text an app fitted to a drawing, with no opt-out.

## Built

- `crates/dovetail-core/src/settings.rs`: `SystemSettings`, readers, `system_settings`, `set_system_settings`, `MIN_TEXT_SCALE`, `MAX_TEXT_SCALE`.
- `crates/dovetail-desktop/src/system_settings.rs`: `from_windows`, `from_macos`, `parse_gnome`, tested on every system.
  - Windows (`platform/windows.rs`): `SPI_GETCLIENTAREAANIMATION`, `TextScaleFactor`, `GetCaretBlinkTime`, `GetDoubleClickTime`, `SM_CXDOUBLECLK`/`SM_CYDOUBLECLK`.
  - macOS (`platform/macos.rs`): `accessibilityDisplayShouldReduceMotion`, `NSEvent.doubleClickInterval`, `NSTextInsertionPointBlinkPeriodOn`, `NSScroller` style. Text scale is always 1.
  - GNOME via `gsettings`: `enable-animations`, `text-scaling-factor`, `cursor-blink`, `cursor-blink-time`, mouse `double-click`. Distance is always 4.
- `crates/dovetail-desktop/src/app/lifecycle.rs`: `refresh_system` (at `ThemeChanged` and focus) and `pass_settings` (before each wait, so a self-test's settings reach sessions).
- `crates/dovetail-session/src/lib.rs`: `Settings` (caret blink, `double_click_time`, `double_click_distance`, `overlay_scrollbars`), `From<SystemSettings>`, `Session::set_settings` (new blink rate at once; caret stays on when blinking stops).
- `crates/dovetail-core/src/frame.rs`: `request_frame`, `frame_requested`, `start_frame`. A build or removal drops the component's pending request.
- Desktop frame pacing: starts a frame no sooner than three quarters of the display's frame after the last (`Shell::frame_gap`, from the monitor rate, or 60 Hz).
- `crates/dovetail-testing/src/lib.rs`: `FRAME` (1/60 s); `advance` gives frames in order with timers and session deadlines (caret blink); `Options::settings` installs a `SystemSettings`, reset when the `TestUi` drops.
- `crates/dovetail-core/src/animate.rs`: `Curve`, `Transition` (`NONE`, `millis`, `new`), `Animate`, `use_animated`; in the facade's prelude.
- `Style::offset`, `Style::opacity` (counted by `Style::affects_layout`); `LayoutBox::opacity`; a layer takes its element's opacity; the parent clip still applies to a moved box; opacity change is damage.
- `dovetail-theme`: `TextTheme::scaled`; `Motion` (`short` 120 ms, `medium` 250 ms, `EaseOut`; `Motion::none()`) in `ThemeData::motion`; with no `Theme`, `theme()` gives the light theme with scaled text.
- Controls: `Toggle` slides its knob (offset) and mixes track colours; `CheckBox` fades fill and tick (border out as fill comes in); both over the short time. `Collapsible` fades content in and slides it 8 pixels over the medium time. The outermost `Theme` fades its `ColorScheme` over the medium time, keeping its last theme apart from its signal so it does not rebuild itself.
- `Image` has `always_play`; with less motion it returns to frame one and stops its timer, and plays from the start when motion returns.
- `examples/motion`: each setting's value; switch, check box and section sharing one value; a box "Move" slides 200 pixels in 300 ms; a text field; a double-click pad; an animated picture. `--self-test` sets each setting, checks the move ends within a frame and that, with less motion, the animated picture stays on one frame. CI runs it on all three systems.
- Tests: `crates/dovetail-core/tests/settings.rs`; `crates/dovetail-testing/tests/{settings,frames,animate,text_scale,windows}.rs`; `crates/dovetail-controls/tests/{motion,media}.rs`; offset and opacity GPU tests in `crates/dovetail-render/tests/paint.rs`.

## Left to do

- [ ] Windows, with `examples/motion` running, change each in Settings and check the app follows (criterion 1). Done on Linux (GNOME) and macOS.
  - Less motion ("Animation effects"): controls stop sliding and the picture stops.
  - Text size: text grows. Check `TextScaleFactor` matches what Settings shows, and changes while running.
  - Caret blink rate, and blinking off: the caret follows.
  - Double-click time: a slow double-click counts only when the time allows.

## Notes

- Windows' double-click rectangle is centred on the first click, so the distance is half its size: 2 pixels with the usual setting.
- macOS has no readable setting to stop caret blinking, so it always blinks. `cursor-blink-time` on GNOME is a whole blink; the caret is on for half of it.
- Reading GNOME's settings runs `gsettings` once per setting, about ten times when a window comes to the front. If slow, use one `gsettings list-recursively` per schema.
- The desktop reads system settings again when a window comes to the front, so a self-test that sets its own sees the system's again if it loses and regains focus.
- Animate how far a change has gone (0 to 1) and mix the theme's colours with it. Animating the colours themselves held each control back by its own transition after each theme-fade step: 23 frames instead of 15 across 200 controls.
- A theme fade over 200 controls (40 rows of five) cost 2.1 ms average, 2.4 ms most, to build and lay out per frame in release, without painting. So the whole theme fades.
- `Collapsible` is laid out at full height at once: easing height needs the content's size before layout, which nothing gives yet. Its content exists at once for keys and assistive tools, and stays until faded on close.
- The example's self-test does not count frames: the real mouse still reaches its window, and a move over a button draws one ([#32](https://github.com/obsidianreachltd/dovetail-ui/issues/32)). It checks that the animated picture stays on one frame with less motion. "No frames while still" is checked by `frames.rs` and the real-window test in `windows.rs`.
- The `motion` self-test's move took 304 to 314 ms in 15 to 17 frames. Its check allows the longest gap between two frames, so slower displays pass.
- A timer or frame callback may fire after its component has gone. Callbacks must stop when their state has gone (now the rule of [D0046](M36-callbacks-end-with-component.md)).
- Tests that check what a change shows, not how it moves, set less motion or move the clock past the transition.

## Follow-up

- Native settings change notifications (`WM_SETTINGCHANGE` and the others), if a change while the app stays in front must be seen.
- Draw see-through groups to a texture, if a fading control with overlapping children needs it.
- Ease `Collapsible`'s height, once layout can give a content size first.
