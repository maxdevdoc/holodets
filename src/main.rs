//! «Холодец сбежал»: вы холодец на новогоднем столе, до боя курантов надо уползти из кухни.
//! Масштаб: единица мира = 20 см (так мягкое тело считается устойчиво), тяготение подобрано под него.
//!
//! Флаги страницы: `?play=1` без титула, `?fps=1` счётчик кадров, `?pilot=1` играет сама (проверка и видео).
mod jelly;
mod kitchen;
mod pilot;
mod play;

use we::prelude::*;

fn main() {
    let mut app = we::app("Холодец сбежал");
    app.insert_resource(Gravity(Vec3::NEG_Y * 25.0))
        .insert_resource(Heightfield::flat(0.0, 40.0))
        .insert_resource(PoseCatalog::new().pose("table", [5.0, 7.5, 7.0], [0.0, 3.5, 0.0]))
        .insert_resource(Atmosphere {
            sky: Color::srgb(0.02, 0.025, 0.05),
            ambient: Color::srgb(1.0, 0.86, 0.72),
            ambient_brightness: 260.0,
            fog_color: Color::srgb(0.05, 0.04, 0.04),
            fog_density: 0.0,
            volumetric_density: 0.0,
            beam: 0.0,
            ..default()
        });
    jelly::build(&mut app);
    kitchen::build(&mut app);
    play::build(&mut app);
    pilot::build(&mut app);
    app.run();
}
