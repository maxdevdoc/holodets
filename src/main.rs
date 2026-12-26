//! «Холодец сбежал»: вы холодец на новогоднем столе, до боя курантов надо уползти из кухни, а внизу бегает пёс.
//! Масштаб: единица мира = 20 см (так мягкое тело считается устойчиво), тяготение подобрано под него.
//!
//! Флаги страницы: `?play=1` без титула, `?fps=1` счётчик кадров, `?pilot=1` играет сама (проверка и видео).
mod dog;
mod guide;
mod goo;
mod hostess;
mod intro;
mod jelly;
mod kitchen;
mod light;
mod pilot;
mod play;
mod warm;

use we::prelude::*;

fn main() {
    let mut app = we::app("Холодец сбежал");
    app.insert_resource(Gravity(Vec3::NEG_Y * 25.0))
        .insert_resource(Heightfield::flat(0.0, 60.0))
        .insert_resource(PoseCatalog::new().pose("table", [-23.0, 8.0, 5.5], [-11.0, 2.5, 0.5]).pose("floor", [13.5, 3.5, 7.5], [2.0, 1.5, 1.0]).pose("food", [-14.5, 5.6, 3.6], [-14.9, 3.8, 0.0]).pose("gap", [-6.0, 7.2, 2.6], [5.0, 3.0, -1.0]).pose("end", [13.5, 6.2, 2.2], [23.5, 2.5, 0.0]))
        .insert_resource(Atmosphere {
            sky: Color::srgb(0.02, 0.025, 0.05),
            ambient: Color::srgb(1.0, 0.86, 0.72),
            ambient_brightness: 330.0,
            fog_color: Color::srgb(0.05, 0.04, 0.04),
            fog_density: 0.0,
            volumetric_density: 0.0,
            beam: 0.0,
            ..default()
        });
    jelly::build(&mut app);
    kitchen::build(&mut app);
    light::build(&mut app);
    play::build(&mut app);
    dog::build(&mut app);
    guide::build(&mut app);
    goo::build(&mut app);
    hostess::build(&mut app);
    intro::build(&mut app);
    pilot::build(&mut app);
    warm::build(&mut app);
    app.run();
}
