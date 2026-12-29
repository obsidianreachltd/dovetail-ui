# 8. A canvas

Controls cover most of an application, but some things must be drawn: a map, a chart, a circuit board, a plan of a garden. In this chapter Garden Planner gains a plan of the bed, drawn on the GPU with wgpu, in a dock panel between the plants and the details. Click a plant to choose it, drag it to move it, and turn the wheel to zoom.

A canvas is an ordinary element. It takes part in layout, is clipped like any other, has a role and a label for screen readers, and gets the pointer and the wheel. Only its painting is your own.

## Where each plant is

A plan needs places. Each plant gains `x` and `y`, in centimetres from the bed's top-left corner, and the bed has a size:

<!-- sample: src/bin/chapter-08.rs#bed -->
```rust
/// The bed's width and depth, in centimetres.
const BED: (f32, f32) = (600.0, 400.0);

/// A free place for the `n`th plant: across the bed in rows.
fn place_for(n: usize) -> (f32, f32) {
    let across = 6;
    let (column, row) = (n % across, (n / across) % 4);
    (50.0 + 100.0 * column as f32, 50.0 + 100.0 * row as f32)
}
```

The file must keep the places too, so its format changes. Change a format with care: people have files in the old one. The header says which version a file is, and the old version still opens, with its plants placed in rows:

<!-- sample: src/bin/chapter-08.rs#format -->
```rust
/// The first line of every `.garden` file. Version 2 adds each plant's
/// place; version 1 files still open, with the plants placed in rows.
const HEADER: &str = "dovetail-garden 2";
const HEADER_1: &str = "dovetail-garden 1";

impl Garden {
    /// The file's text: the header, then a line for each plant, as
    /// `plant ID KIND SPACING PERENNIAL X Y NAME`.
    fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for p in &self.plants {
            let perennial = u8::from(p.perennial);
            text += &format!(
                "plant {} {} {} {perennial} {} {} {}\n",
                p.id, p.kind, p.spacing, p.x, p.y, p.name
            );
        }
        text
    }

    /// Reads a file's text, of either version, or says what is wrong.
    fn from_text(text: &str) -> Result<Garden, String> {
        let mut lines = text.lines();
        let version = match lines.next() {
            Some(HEADER) => 2,
            Some(HEADER_1) => 1,
            _ => return Err("this is not a garden file".to_string()),
        };
            let count = if version == 1 { 6 } else { 8 };
            let words: Vec<&str> = line.splitn(count, ' ').collect();
            let (id, kind, spacing, perennial, place, name) = match words[..] {
                [_, id, kind, spacing, perennial, name] if version == 1 => {
                    let place = place_for(garden.plants.len());
                    (id, kind, spacing, perennial, place, name)
                }
                [_, id, kind, spacing, perennial, x, y, name] => {
                    let x = x.parse().map_err(|_| bad())?;
                    let y = y.parse().map_err(|_| bad())?;
                    (id, kind, spacing, perennial, (x, y), name)
                }
                _ => return Err(bad()),
            };
```

The sample leaves out the lines that are the same as in chapter 6: the loop over the lines, which makes `bad`, and the end, which builds each `Plant`, now with its `x` and `y`. The whole function is in [`chapter-08.rs`](../../examples/guide/src/bin/chapter-08.rs).

Saving always writes the new version.

## Drawing with wgpu

Applications draw with Dovetail's own wgpu, so the canvas and the rest of the window share one GPU device:

<!-- sample: src/bin/chapter-08.rs#imports -->
```rust
use dovetail::render::wgpu::util::DeviceExt;
use dovetail::render::{CanvasFrame, CanvasPainter, GpuGeneration, wgpu};
```

A canvas is painted by a `CanvasPainter`. Its `paint` is given a `CanvasFrame`:

- **`device` and `queue`**, to make buffers and send work.
- **`format`**, the texture's format, which a pipeline must match.
- **`viewport`**, the canvas's place in the texture, and **`scale`**, physical pixels for each logical pixel.
- **`generation`**, a `GpuGeneration` that changes when the GPU device is lost and replaced.
- **`begin(label)`**, which starts a render pass already set to the canvas's viewport and clip.

Garden Planner draws circles and boxes. Each shape is one *instance* of a quad, and the shader, [`plan.wgsl`](../../examples/guide/src/bin/plan.wgsl), colours each pixel by its distance from the shape's edge, so edges stay smooth at any zoom:

<!-- sample: src/bin/chapter-08.rs#painter -->
```rust
/// One shape for the GPU: where it is, what it is and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    /// A circle round `centre`.
    Circle {
        centre: (f32, f32),
        radius: f32,
        colour: Color,
    },
    /// A box from `(x0, y0)` to `(x1, y1)`.
    Box {
        rect: (f32, f32, f32, f32),
        colour: Color,
    },
}

impl Shape {
    /// The shape's twelve floats, as the shader reads them.
    fn floats(self) -> [f32; 12] {
        let (place, kind, c) = match self {
            Shape::Circle {
                centre,
                radius,
                colour,
            } => ([centre.0, centre.1, radius, 0.0], 0.0, colour),
            Shape::Box {
                rect: (x0, y0, x1, y1),
                colour,
            } => {
                let place = [
                    (x0 + x1) / 2.0,
                    (y0 + y1) / 2.0,
                    (x1 - x0) / 2.0,
                    (y1 - y0) / 2.0,
                ];
                (place, 1.0, colour)
            }
        };
        let [r, g, b] = [c.r, c.g, c.b].map(linear);
        let [x, y, w, h] = place;
        [x, y, w, h, kind, 0.0, 0.0, 0.0, r, g, b, c.a]
    }
}

/// An sRGB value as linear light, which the canvas's texture takes.
fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Draws the plan. A new painter is made whenever the plan changes, and
/// the canvas is painted again.
struct PlanPainter {
    /// The pipeline, kept between painters.
    pipeline: Rc<RefCell<Option<Pipeline>>>,
    shapes: Vec<Shape>,
    camera: Camera,
}

/// What the GPU keeps between frames.
struct Pipeline {
    /// The GPU device's generation and the texture's format it was made
    /// for. When either changes, it is made again.
    made_for: (GpuGeneration, wgpu::TextureFormat),
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl CanvasPainter for PlanPainter {
    fn paint(&self, frame: &mut CanvasFrame<'_>) {
        let mut kept = self.pipeline.borrow_mut();
        // A lost GPU device is replaced with a new generation, and
        // everything made with the old one must be made again.
        if kept
            .as_ref()
            .is_none_or(|p| p.made_for != (frame.generation, frame.format))
        {
            *kept = Some(make_pipeline(frame));
        }
        let Some(gpu) = kept.as_ref() else { return };
        if self.shapes.is_empty() {
            return;
        }
        let floats: Vec<f32> = self.shapes.iter().flat_map(|s| s.floats()).collect();
        let shapes = frame
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("plan shapes"),
                contents: &bytes(&floats),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let [_, _, w, h] = frame.viewport;
        let c = self.camera;
        let view = [c.origin.x, c.origin.y, c.zoom, frame.scale, w, h, 0.0, 0.0];
        let uniform = frame
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("plan view"),
                contents: &bytes(&view),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let group = frame.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("plan view"),
            layout: &gpu.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let mut pass = frame.begin("plan");
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, shapes.slice(..));
        pass.draw(0..6, 0..self.shapes.len() as u32);
    }
}

/// Floats as bytes, for a buffer.
fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}
```

Three things here matter for any canvas:

- **Colours from the theme are sRGB.** The canvas's texture takes linear light, so convert them, as `linear` does. Otherwise colours come out too light.
- **Keep the pipeline between painters.** A new painter is made every time the plan changes, but making a pipeline is slow. The painter holds it in an `Rc<RefCell<..>>` made with `use_state`, so it lasts as long as the plan.
- **Make it again after a device loss.** When a GPU device is lost, Dovetail makes a new one, with a new `generation`. Anything made with the old device is useless, so the pipeline remembers the generation and format it was made for, and is made again when either changes.

The pipeline itself is plain wgpu:

<!-- sample: src/bin/chapter-08.rs#pipeline -->
```rust
/// The plan's render pipeline: one quad for each shape, from `plan.wgsl`.
fn make_pipeline(frame: &CanvasFrame<'_>) -> Pipeline {
    let device = frame.device;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("plan"),
        source: wgpu::ShaderSource::Wgsl(include_str!("plan.wgsl").into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("plan view"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("plan"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    // Three vec4s for each shape: where, what, and its colour.
    let attributes = [0, 1, 2].map(|i| wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x4,
        offset: 16 * i as u64,
        shader_location: i,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("plan"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: 48,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: frame.format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    Pipeline {
        made_for: (frame.generation, frame.format),
        pipeline,
        layout,
    }
}
```

A whole pipeline is a lot of code for circles and boxes. It is shown here because it is what you write for anything Dovetail does not draw for you. The [GPU canvas example](../../examples/gpu-canvas/src/main.rs) draws a board with thousands of shapes the same way.

## The plan component

`Plan` is a component like any other. It keeps the pipeline, the canvas's size, the zoom and any drag in state. It uses these, as well as the imports above:

<!-- sample: src/bin/chapter-08.rs#plan-imports -->
```rust
use dovetail::controls::Camera;
use dovetail::{CursorIcon, PointerHandler, PointerKind, WheelEvent};
```

`Camera` turns the garden's units into the canvas's pixels, and back. The plan starts with two constants: `SLOP`, how far a press may move and still be a click, and `MARGIN`, the space round the bed:

<!-- sample: src/bin/chapter-08.rs#plan -->
```rust
/// How far the pointer may move and still count as a click, in pixels.
const SLOP: f32 = 4.0;

/// Space round the bed when the plan fits it to the canvas, in pixels.
const MARGIN: f32 = 16.0;

/// The plan of the garden: the bed, and each plant as a circle as wide as
/// its spacing. Click a plant to choose it, drag it to move it, and turn
/// the wheel to zoom.
#[component]
fn Plan(parts: Parts) -> View {
    let t = theme();
    let doc = parts.doc;
    let pipeline = use_state(|| Rc::new(RefCell::new(None::<Pipeline>))).get();
    let size = use_state(Size::default);
    // None while the whole bed is shown; the wheel sets a camera of its own.
    let zoomed = use_state(|| None::<Camera>);
    // The plant being dragged, the drag's number and where it started.
    let drag = use_state(|| None::<(u64, u64, (f32, f32))>);
    let drags = use_state(|| 0u64);
    let camera = zoomed
        .get()
        .unwrap_or_else(|| Camera::fit(Rect::new(0.0, 0.0, BED.0, BED.1), size.get(), MARGIN));
```

A `Camera` turns centimetres into pixels and back. `Camera::fit` shows the whole bed with a margin round it, and the wheel replaces it with a camera of its own.

### Colours of your own

The plan needs colours the theme does not have: one for each kind of plant, and the soil. Like every other colour, they belong in the theme, so the dark theme can have its own. A theme holds values of an application's own as *extensions*, one of each type:

<!-- sample: src/bin/chapter-08.rs#plan-colours -->
```rust
/// The plan's own colours, which Garden Planner adds to each theme: one
/// for each kind of plant, in the order the Kind menu shows them, and the
/// bed's soil.
#[derive(Clone, Debug, PartialEq)]
struct PlanColours {
    kinds: [Color; 4],
    soil: Color,
}

impl PlanColours {
    /// Colours that stand out on the light theme's background.
    const LIGHT: PlanColours = PlanColours {
        kinds: [
            Color::hex(0x2e7d32),
            Color::hex(0x00796b),
            Color::hex(0xc62828),
            Color::hex(0x8e24aa),
        ],
        soil: Color::hex(0xd7ccc8),
    };

    /// Colours that stand out on the dark theme's background.
    const DARK: PlanColours = PlanColours {
        kinds: [
            Color::hex(0x81c784),
            Color::hex(0x4db6ac),
            Color::hex(0xef9a9a),
            Color::hex(0xce93d8),
        ],
        soil: Color::hex(0x4e342e),
    };
}

/// Garden Planner's theme for `brightness`: made from its green, with the
/// plan's colours added.
fn garden_theme(brightness: Brightness) -> ThemeData {
    let plan = if brightness == Brightness::Dark {
        PlanColours::DARK
    } else {
        PlanColours::LIGHT
    };
    ThemeData::from_seed(LEAF, brightness).with_extension(plan)
}
```

`with_extension` adds a value to a theme, and `t.extensions.get::<PlanColours>()` reads it back, or gives `None` when the theme has none. `App` makes the two themes once, with `use_state`, and gives them to `Theme`:

<!-- sample: src/bin/chapter-08.rs#themes -->
```rust
// Made once: a theme with extensions is the same theme only while it
// has the same extensions, not equal ones.
let (light, dark) = use_state(|| {
    (
        garden_theme(Brightness::Light),
        garden_theme(Brightness::Dark),
    )
})
.get();
```

A theme compares its extensions by identity, not by value, so a theme made again on each build would count as a new theme each time, and build everything that reads it again. Making each once avoids that.

Extensions do not follow the system's high contrast, as the theme's own colours do. An application that wants them to reads `dovetail::system_appearance().high_contrast` while it builds, and uses a set of its own.

Each time the plan is built, it lists the shapes to draw: the bed, a ring round the chosen plant, and each plant as a circle as wide as its spacing, coloured by its kind from the theme's `PlanColours`:

<!-- sample: src/bin/chapter-08.rs#shapes -->
```rust
let chosen = parts.chosen();
// The plan's colours from the theme, or the light ones if a theme
// has none.
let plan = t
    .extensions
    .get::<PlanColours>()
    .cloned()
    .unwrap_or(PlanColours::LIGHT);
let mut shapes = vec![Shape::Box {
    rect: (0.0, 0.0, BED.0, BED.1),
    colour: plan.soil,
}];
for plant in doc.read(|g| g.plants.clone()) {
    let radius = plant.spacing / 2.0;
    if Some(plant.id) == chosen {
        // A ring round the chosen plant, four pixels wide.
        shapes.push(Shape::Circle {
            centre: (plant.x, plant.y),
            radius: radius + 4.0 / camera.zoom,
            colour: t.colors.on_surface,
        });
    }
    shapes.push(Shape::Circle {
        centre: (plant.x, plant.y),
        radius,
        colour: plan.kinds[plant.kind],
    });
}
```

Because the colours come from the theme, the plan follows the light and dark themes with the rest of the window.

## The pointer and the wheel

The pointer's position comes in logical pixels from the canvas's top-left corner. The camera turns it into centimetres:

<!-- sample: src/bin/chapter-08.rs#pointer -->
```rust
let pointer = PointerHandler::new(move |e| {
    let at = camera.to_world((e.x, e.y));
    match e.kind {
        PointerKind::Down => {
            let hit = doc.read(|g| plant_at(g, at));
            match hit {
                Some((index, id)) => {
                    parts.selection.select_only(index, ViewKey::from(id));
                    drags.update(|n| *n += 1);
                    drag.set(Some((id, drags.get(), (e.x, e.y))));
                }
                None => parts.selection.clear(),
            }
        }
        PointerKind::Move => {
            let Some((id, number, from)) = drag.get() else {
                return;
            };
            let moved = (e.x - from.0).hypot(e.y - from.1);
            if moved < SLOP {
                return;
            }
            // Every move in one drag joins one step, so Undo puts the
            // plant back where the drag started.
            let (x, y) = (at.x.clamp(0.0, BED.0), at.y.clamp(0.0, BED.1));
            doc.edit_joined("Move plant", &format!("move {number}"), |g| {
                if let Some(p) = g.plants.iter_mut().find(|p| p.id == id) {
                    (p.x, p.y) = (x.round(), y.round());
                }
            });
        }
        PointerKind::Up => drag.set(None),
    }
});
let wheel = Callback::new(move |e: WheelEvent| {
    let factor = Camera::wheel_factor(e.dy);
    zoomed.set(Some(camera.zoom_at((e.x, e.y), factor)));
});
```

- **Down** chooses the plant under the pointer, using the same `Selection` as the table, so the table and the details follow. On the bed, it chooses nothing.
- **Move** drags the chosen plant, once the pointer has moved more than a few pixels, so a click that wobbles does not move anything. Every move in one drag is joined into one step with `edit_joined`, so one Undo puts the plant back where the drag started.
- **The wheel** zooms in or out about the pointer, so what is under it stays there. `Camera::wheel_factor` turns the wheel's distance into a factor, the same for every application.

Finding the plant under the pointer is plain arithmetic. The last plant drawn is on top, so it is looked for first:

<!-- sample: src/bin/chapter-08.rs#hit -->
```rust
/// The index and id of the plant at `at`, in centimetres: the last drawn,
/// which is on top.
fn plant_at(garden: &Garden, at: Point) -> Option<(usize, u64)> {
    let (index, plant) = garden.plants.iter().enumerate().rev().find(|(_, p)| {
        let radius = (p.spacing / 2.0).max(5.0);
        (p.x - at.x).hypot(p.y - at.y) <= radius
    })?;
    Some((index, plant.id))
}
```

## The element

Last, the plan is an element that fills its panel, clips what is drawn outside it, and says what it shows:

<!-- sample: src/bin/chapter-08.rs#element -->
```rust
    let painter = PlanPainter {
        pipeline,
        shapes,
        camera,
    };
    let count = doc.read(|g| g.plants.len());
    Element::new(ElementKind::Box)
        .style(Style {
            width: Length::Fill,
            height: Length::Fill,
            clip: true,
            ..Style::default()
        })
        .role(Role::Canvas)
        .label(format!(
            "Plan of the garden: {}",
            count_text(count).to_lowercase()
        ))
        // The closed hand while a plant is held.
        .cursor(if drag.get().is_some() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Default
        })
        .on_pointer(pointer)
        .on_wheel(wheel)
        .on_size(Callback::new(move |wh: Size| {
            if size.get() != wh {
                size.set(wh);
            }
        }))
        .canvas(dovetail::render::canvas(painter))
        .into()
}
```

- **`role(Role::Canvas)` and `label`** tell a screen reader what it is. The label changes as plants are added, so it is never stale. Chapter 9 makes the plan usable from the keyboard too.
- **`on_size`** keeps the canvas's size, which `Camera::fit` needs. It sets the state only when the size changes, so it does not build the plan again for nothing.
- **`cursor`** makes the pointer a closed hand while a plant is held. The section below says more.
- **`canvas`** gives the element its painter.

The plan goes in the dock as a third panel, `"plan" => ui! { Plan { parts: parts } }`, between the plants and the details.

## Following the pointer

`on_pointer` gets moves only while a button is held. To follow the pointer with no button down, as for a preview of what a click would place or a status bar that shows where the pointer is, give the element an `on_pointer_move`. Its events have the same fields, with `x` and `y` from the element's corner. `on_hover` says when the pointer leaves, so what follows it can be hidden.

Whatever reads the place is built again as the pointer moves. Keep it in a signal of its own, read by a small component.

## The pointer's shape

Over most of a window the pointer is the system's arrow. An element asks for another shape with `cursor`, as the plan does while a plant is held. The plan is built again when the drag starts and when it ends, so the shape follows the drag. On Windows the closed hand is the four-way arrow, because Windows has no hand of its own.

Dovetail's controls already ask for their shapes:

| Over | Shape |
|---|---|
| text you can type in or select | the I-beam, `Text` |
| a link | the pointing hand, `Pointer` |
| a splitter, or a column's edge in a table | a double arrow, `ColResize` or `RowResize` |
| a colour area | a cross, `Crosshair` |
| anything disabled | the arrow, `Default` |

Buttons, menus, tabs, scroll bars and sliders keep the arrow, as each system does. Ask for a shape only where something is dragged, typed in or followed, and choose from the table on `CursorIcon`: some other shapes are only the arrow on some systems.

Two more methods set the shape:

- **`cursor_at`** works out the shape from where the pointer is inside the element. It is given a `CursorQuery`, with the pointer's position, the text under it and the modifier keys held, and returns `None` to keep the element's `cursor`. Rich text uses it to show the hand over a link.
- **`busy(true)`** marks an element and everything inside it as busy, while long work runs. The pointer shows the busy shape over it, and screen readers are told. It does not stop clicks, so disable the controls inside as well if they must not be used meanwhile.

In tests, `cursor_over` moves the pointer onto an element and gives the shape there, and `cursor_icon` gives the shape now. The plan's self-test holds a plant and waits for the closed hand.

## Long work

A big garden has many plants, and checking that none is too close to another means comparing every pair. Work like that must not run on the user interface's thread: while it runs, the window cannot draw or answer clicks. Garden Planner's "Check spacing" command runs it on another thread, shows its progress with a Cancel button, and then says what it found in a dialog.

What the check is doing is kept in state, so the window can show it:

<!-- sample: src/bin/chapter-08.rs#check-state -->
```rust
/// The spacing check: not running, running, or showing what it found.
#[derive(Clone, Debug, Default, PartialEq)]
enum Check {
    #[default]
    Idle,
    /// Its task, how far it has got, and whether its progress shows yet.
    Running {
        task: Task,
        progress: Option<Progress>,
        shown: bool,
    },
    /// The pairs of plants it found too close.
    Found(Vec<(String, String)>),
    /// It stopped with an error.
    Failed,
}
```

`Parts` has a `check: Signal<Check>`, made with `use_state(Check::default)`, and the command starts the check unless one is running:

<!-- sample: src/bin/chapter-08.rs#check-command -->
```rust
.define("plant.check", "Check spacing", None, move || {
    check_spacing(p)
})
.enabled_when("plant.check", move || {
    !matches!(p.check.get(), Check::Running { .. })
});
```

### A task

`spawn_task` runs a closure on a thread of its own. Its parts come from `dovetail`, and the dialog and progress box shown below from `dovetail::controls` and `dovetail::documents`:

<!-- sample: src/bin/chapter-08.rs#task-imports -->
```rust
use dovetail::controls::{Dialog, DialogButton};
use dovetail::documents::TaskProgress;
use dovetail::{Cancelled, Progress, Task, TaskEnd, spawn_task};
```

<!-- sample: src/bin/chapter-08.rs#check -->
```rust
/// Checks, on another thread, that no two plants are closer than their
/// spacing, then shows what it found.
fn check_spacing(p: Parts) {
    let plants = p.doc.read(|garden| garden.plants.clone());
    let task = spawn_task(
        move |cx| {
            let mut crowded = Vec::new();
            for (i, a) in plants.iter().enumerate() {
                // Stops here once Cancel is pressed.
                cx.check()?;
                cx.progress(i as f32 / plants.len() as f32, a.name.clone());
                for b in &plants[i + 1..] {
                    let apart = (a.x - b.x).hypot(a.y - b.y);
                    if apart < (a.spacing + b.spacing) / 2.0 {
                        crowded.push((a.name.clone(), b.name.clone()));
                    }
                }
            }
            Ok::<_, Cancelled>(crowded)
        },
        // These come later, on the UI thread. They belong to the component
        // that started the check, so if its window closes first, they never
        // run.
        Some(Callback::new(move |now: Progress| {
            p.check.update(|check| {
                if let Check::Running { progress, .. } = check {
                    *progress = Some(now);
                }
            });
        })),
        Callback::new(move |end: TaskEnd<Vec<(String, String)>, Cancelled>| {
            p.check.update(|check| {
                *check = match end {
                    TaskEnd::Done(crowded) => Check::Found(crowded),
                    TaskEnd::Cancelled => Check::Idle,
                    TaskEnd::Failed(_) | TaskEnd::Panicked(_) => Check::Failed,
                };
            });
        }),
    );
    p.check.set(Check::Running {
        task,
        progress: None,
        shown: false,
    });
    // The progress shows only once the check has run for a moment, so a
    // quick one does not flash a box.
    Task::after(
        Duration::from_millis(300),
        Callback::new(move |()| {
            p.check.update(|check| {
                if let Check::Running { shown, .. } = check {
                    *shown = true;
                }
            });
        }),
    );
}
```

- **The work** gets its own copy of the plants, because the garden may change while it runs. It is given a `TaskContext`, `cx`.
- **`cx.progress`** reports how far it has got, from 0 to 1, and what it is doing. Only the latest report reaches the window, so the work can call it as often as it likes.
- **`cx.check()?`** returns `Cancelled` once the task has been cancelled, so the work stops soon after Cancel is pressed.
- **The two callbacks** run on the user interface's thread: the first with each progress report, the second once with how the task ended. `TaskEnd` says whether it was `Done`, `Cancelled`, `Failed` or `Panicked`.
- **`Task::after`** is a timer: it calls its callback once the time has passed, on the user interface's thread. Here it shows the progress only once the check has run for 300 milliseconds, so a quick check does not flash a box on the screen. Use it for anything that should happen later, rather than a thread that sleeps.
- **Later callbacks end with their component.** A callback, a timer or a task belongs to the component that made it, here the one that defined the command. If the window closes first, taking that component with it, they are dropped and never run, so `update` is safe in them. `try_update`, which changes the state only if it is still there, is needed only for state the code reaches some other way, such as a handle kept outside its component.

The `Task` that `spawn_task` and `Task::after` give can be copied into closures. `task.cancel()` stops it.

A thread that keeps the processor busy can slow painting, even though the window's own thread is free. Start work that no one is waiting for with `spawn_task_with` and `TaskPriority::Background`: it gives way to painting, and takes longer. If the user starts to wait for it, `task.set_priority(TaskPriority::Normal)` raises it, though Linux usually refuses. The spacing check keeps the normal priority, as the user asked for it.

### Progress and dialogs

The check's state decides what shows above the window:

<!-- sample: src/bin/chapter-08.rs#check-view -->
```rust
/// The check's progress while it runs, then what it found.
fn check_view(p: Parts) -> View {
    match p.check.get() {
        Check::Running {
            task,
            progress,
            shown: true,
        } => ui! {
            TaskProgress {
                title: "Checking spacing",
                progress: progress,
                on_cancel: move |()| task.cancel(),
            }
        },
        Check::Found(crowded) if crowded.is_empty() => {
            answer(p, "No plants are too close.".to_string())
        }
        Check::Found(crowded) => {
            let pairs: Vec<String> = crowded
                .iter()
                .map(|(a, b)| format!("{a} and {b}"))
                .collect();
            answer(p, format!("Too close: {}.", pairs.join(", ")))
        }
        Check::Failed => answer(p, "The check stopped with an error.".to_string()),
        _ => View::Empty,
    }
}

/// A box that says what the check found, until OK is pressed.
fn answer(p: Parts, found: String) -> View {
    ui! {
        Dialog {
            title: "Spacing",
            message: found,
            buttons: vec![DialogButton::new("OK", move || p.check.set(Check::Idle))],
            on_cancel: move |()| p.check.set(Check::Idle),
        }
    }
}
```

- **`TaskProgress`**, from `dovetail::documents`, shows a progress bar, what the work said it is doing, and a Cancel button.
- **`Dialog`**, from `dovetail::controls`, asks a question or gives a message above the window, and nothing behind it can be used until it closes. Its first button takes focus, so Enter presses it, and Escape calls `on_cancel`. Show it only while it is needed, as here: the application keeps whether it is open in its own state.
- **The words are made here**, while the window builds, not in the task's callback. Chapter 9 turns them into messages, which must be read while the window builds, in the window's language.

`check_view(parts)` goes inside the `DocumentFrame`, after the settings window. The check's command is in the Plant menu and on the toolbar.

In a test without a window, `ui.run_tasks()` waits for the tasks to end and gives their results to their callbacks, and `ui.advance(time)` moves the clock so that timers fire ([chapter 10](10-testing.md)).

## What you have

A plan of the garden, drawn on the GPU, which follows the theme, chooses and moves plants with the pointer, shows a closed hand while one is held, zooms with the wheel, and survives the loss of the GPU device. A spacing check runs on another thread, with its progress, a Cancel button, and a dialog with what it found. The program is [`chapter-08.rs`](../../examples/guide/src/bin/chapter-08.rs), with its shader in [`plan.wgsl`](../../examples/guide/src/bin/plan.wgsl).

Next: [Accessibility and localisation](09-accessibility-and-localisation.md), where Garden Planner can be used without a mouse or without seeing it.
