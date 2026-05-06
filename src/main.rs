extern crate find_folder;
extern crate piston_window;

use std::time::Instant;

use piston_window::color::BLACK;
use piston_window::types::Color;
use piston_window::*;

use crate::building::Building;
use crate::entity::Entity;
use crate::person::Gender;
use crate::person::PersonBuilder;
use crate::world::World;

mod building;
mod elevator;
mod elevator_shaft;
mod entity;
mod floor;
mod ipc;
mod name_generator;
mod person;
mod screenshot;
mod world;

static GREY: Color = [
    0x16 as f32 / 255.0,
    0x16 as f32 / 255.0,
    0x18 as f32 / 255.0,
    1.0,
];
static WHITE: Color = [
    0xf2 as f32 / 255.0,
    0xf5 as f32 / 255.0,
    0xf4 as f32 / 255.0,
    1.0,
];

fn draw_building(mut window: &mut PistonWindow, event: &Event, building: &Building) {
    window.draw_2d(event, |context, graphics, device| {
        let rect = math::margin_rectangle(
            [
                25.0,
                building.altitude as f64,
                building.width as f64,
                building.height as f64,
            ],
            5.0,
        );
        Rectangle::new_border(BLACK, 2.0).draw(
            rect,
            &context.draw_state,
            context.transform,
            graphics,
        );
    });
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
        println!("{:?}", person);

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

    let assets = find_folder::Search::ParentsThenKids(3, 3)
        .for_folder("assets")
        .unwrap();
    println!("{:?}", assets);
    let mut glyphs = window
        .load_font(assets.join("FiraSans-Regular.ttf"))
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

        draw_building(&mut window, &event, &world.building);

        window.draw_2d(&event, |context, graphics, device| {
            clear(GREY, graphics);

            let rect = math::margin_rectangle(
                [25.0, world.building.elevator.altitude as f64 * 100.0, 80.0, 100.0],
                1 as f64 * 5.0,
            );
            Rectangle::new_border(WHITE, 2.0).draw(
                rect,
                &context.draw_state,
                context.transform,
                graphics,
            );

            for i in 0..=10 {
                text::Text::new_color(WHITE, 16)
                    .draw(
                        format!("{}m", i).as_str(),
                        &mut glyphs,
                        &context.draw_state,
                        context.transform.trans(0.0, i as f64 * 100.0 - 2.0),
                        graphics,
                    )
                    .unwrap();
                line(
                    WHITE,
                    1.0,
                    [0.0, i as f64 * 100.0, 20.0, i as f64 * 100.0],
                    context.transform,
                    graphics,
                );
            }
            glyphs.factory.encoder.flush(device);
        });

        // GL context is still current after draw_2d. Service any pending
        // screenshot requests from the IPC thread before the next swap.
        if let Some(rx) = &screenshot_rx {
            while let Ok(req) = rx.try_recv() {
                let result = screenshot::capture(&req.path);
                let _ = req.response.send(result);
            }
        }
    }
}
