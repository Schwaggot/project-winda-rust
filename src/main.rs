extern crate piston_window;

use std::time::Instant;

use piston_window::{BuiltInFont, PistonWindow, RenderEvent, WindowSettings};
use piston_window::texture::TextureSettings;
use piston_window::wgpu;

use crate::building::Building;
use crate::entity::Entity;
use crate::person::Gender;
use crate::person::PersonBuilder;
use crate::world::World;

mod building;
mod elevator;
mod entity;
mod ipc;
mod name_generator;
mod person;
mod screenshot;
mod world;

const GREY: [f32; 4] = [0x16 as f32 / 255.0, 0x16 as f32 / 255.0, 0x18 as f32 / 255.0, 1.0];
const WHITE: [f32; 4] = [0xf2 as f32 / 255.0, 0xf5 as f32 / 255.0, 0xf4 as f32 / 255.0, 1.0];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// Logical window height. Used to flip the y-axis so altitude grows upward.
const WIN_H: f64 = 1080.0;

fn draw_building<G>(c: piston_window::graphics::Context, g: &mut G, building: &Building)
where
    G: piston_window::graphics::Graphics,
{
    use piston_window::graphics::*;

    // Flip y: building sits on the floor, height extends upward.
    let h = building.height as f64;
    let top = WIN_H - building.altitude as f64 - h;
    let rect = math::margin_rectangle([25.0, top, building.width as f64, h], 5.0);
    Rectangle::new_border(BLACK, 2.0).draw(rect, &c.draw_state, c.transform, g);
}

fn main() {
    // Subcommand: `project-winda snap [path]` connects to a running instance
    // and triggers a screenshot.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("snap") {
        let path = args.get(2).map(|s| s.as_str());
        match ipc::snap_subcommand(path) {
            Ok(resp) if resp.starts_with("ok") => std::process::exit(0),
            Ok(_) => std::process::exit(1),
            Err(e) => {
                eprintln!("snap failed: {}", e);
                std::process::exit(1);
            }
        }
    }

    let mut world = World::new();

    let mut num_males = 0;
    let mut num_females = 0;

    for _ in 0..100 {
        let person = PersonBuilder::new().finish();
        let sex = if person.gender == Gender::Male { "M" } else { "F" };
        println!(
            "{:<12} {} age={:>2} h={:.2}m w={:>5.1}kg",
            person.name, sex, person.age, person.height, person.weight,
        );

        if person.gender == Gender::Male {
            num_males += 1;
        } else {
            num_females += 1;
        }
        world.persons.push(person);
    }

    println!(
        "Generated {:?} people ({:?} female and {:?} male)",
        num_males + num_females,
        num_females,
        num_males
    );

    println!("Start: {}", world.building.elevator);

    let start = Instant::now();
    let mut last_time = start.elapsed();

    println!("time\taltitude\tvelocity");

    let mut window: PistonWindow = WindowSettings::new("Project Winda", [1920, 1080])
        .exit_on_esc(true)
        .resizable(false)
        .build()
        .unwrap();

    // Add COPY_SRC so screenshot::capture can read back the rendered frame.
    window.surface_config.usage |= wgpu::TextureUsages::COPY_SRC;
    window.surface
        .configure(&window.device, &window.surface_config);

    let mut glyphs = window
        .load_builtin_font(BuiltInFont::FiraSansRegular, TextureSettings::new())
        .unwrap();

    let screenshot_rx = match ipc::start_listener() {
        Ok(rx) => Some(rx),
        Err(e) => {
            eprintln!("[ipc] failed to start listener: {}", e);
            None
        }
    };

    while let Some(event) = window.next() {
        let current = start.elapsed();
        let elapsed = current - last_time;
        last_time = current;

        world.building.elevator.simulate(elapsed);

        render_frame(
            &mut window,
            &event,
            &world,
            &mut glyphs,
            screenshot_rx.as_ref(),
        );
    }
}

fn render_frame(
    window: &mut PistonWindow,
    event: &piston_window::Event,
    world: &World,
    glyphs: &mut piston_window::Glyphs<'_>,
    screenshot_rx: Option<&std::sync::mpsc::Receiver<ipc::ScreenshotRequest>>,
) {
    let render_args = match event.render_args() {
        Some(a) => a,
        None => return,
    };

    // Only pick up a screenshot request once we know we're going to render -
    // otherwise the request would be dropped without a response.
    let pending_capture: Option<ipc::ScreenshotRequest> =
        screenshot_rx.and_then(|rx| rx.try_recv().ok());

    let surface_texture = match window.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(t) => t,
        _ => return,
    };
    let view = surface_texture
        .texture
        .create_view(&wgpu::TextureViewDescriptor::default());

    let device = window.device.clone();
    let elevator_alt = world.building.elevator.altitude as f64;
    let building = &world.building;
    let (_, command_buffer) = window.g2d.draw(
        &window.surface_config,
        &view,
        render_args.viewport(),
        |c, g| {
            use piston_window::graphics::*;

            clear(GREY, g);

            draw_building(c, g, building);

            // Elevator: 100 px tall, sitting at altitude * 100 above the floor.
            let elev_h = 100.0;
            let elev_top = WIN_H - elevator_alt * 100.0 - elev_h;
            let rect = math::margin_rectangle([25.0, elev_top, 80.0, elev_h], 5.0);
            Rectangle::new_border(WHITE, 2.0).draw(rect, &c.draw_state, c.transform, g);

            for i in 0..=10 {
                let y = WIN_H - (i as f64) * 100.0;
                Text::new_color(WHITE, 16)
                    .draw(
                        format!("{}m", i).as_str(),
                        glyphs,
                        &c.draw_state,
                        c.transform.trans(0.0, y - 2.0),
                        g,
                    )
                    .ok();
                line(WHITE, 1.0, [0.0, y, 20.0, y], c.transform, g);
            }
        },
    );
    window.queue.submit(std::iter::once(command_buffer));

    // Service the screenshot request before presenting (and consuming) the
    // surface texture.
    if let Some(req) = pending_capture {
        let result = screenshot::capture(
            &req.path,
            &window.device,
            &window.queue,
            &surface_texture.texture,
            window.surface_config.width,
            window.surface_config.height,
            window.surface_config.format,
        );
        let _ = req.response.send(result);
    }

    surface_texture.present();
    let _ = device;
}
