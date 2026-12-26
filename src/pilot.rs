//! `?pilot=1`: игра играет сама, нажимая те же клавиши, что и человек. Так проверяется, что из кухни можно сбежать.
//! `?pilot=caught`: не замирает при хозяйке. `?pilot=goo`: лезет в салат и торт. `?alone=1`: хозяйка не приходит.
//! `?pilot=lose`: сползти на пол и ждать пса. `?pilot=back`: сползти и вернуться на стол по лестнице из подарков.
use crate::jelly::{State, View};
use we::bevy::app::PreUpdate;
use we::bevy::input::InputSystems;
use we::bevy::log::info;
use we::prelude::*;

/// Куда ползти: точка на полу или столе и надо ли перед этим прыгнуть (длительность сжатия, с).
type Leg = ([f32; 2], f32);
const WAY: [Leg; 35] = [
    ([-17.9, 0.7], 0.0), ([-16.2, 1.25], 0.0), ([-14.4, 1.0], 0.0), ([-13.4, -0.8], 0.0), ([-11.0, -0.1], 0.0), ([-9.6, -0.6], 0.0), ([-8.7, 0.3], 0.0),
    // через подарки, между свечами, потом через дыру между столами
    ([-5.6, 0.3], 0.6), ([-4.5, -0.1], 0.0), ([-2.5, 0.9], 0.0), ([-2.3, -1.1], 0.0), ([-1.4, 0.0], 0.0), ([0.5, 0.0], 0.2), ([2.9, -0.1], 0.5),
    ([4.0, 1.7], 0.0), ([3.6, 0.0], 0.0), ([3.4, -1.3], 0.0), ([5.3, -1.45], 0.0), ([7.0, -0.2], 0.0), ([7.8, 1.0], 0.0), ([10.0, 1.4], 0.0), ([11.8, 1.5], 0.0), ([11.8, 0.2], 0.0), ([13.1, 0.05], 0.0), ([15.2, 1.2], 0.0), ([15.4, -1.2], 0.0), ([15.5, 0.6], 0.0),
    ([18.8, 0.2], 0.6), ([19.9, -0.8], 0.0), ([19.0, 1.4], 0.0), ([20.1, 0.7], 0.0), ([21.3, 1.0], 0.0), ([21.6, 0.4], 0.0),
    ([24.7, 1.6], 0.3), ([29.5, 5.0], 0.0),
];
/// Отсюда по полу.
const FLOOR: usize = 33;

const LOSE: [Leg; 2] = [([-20.5, 1.4], 0.0), ([-20.7, 4.6], 0.0)];
/// Через всё липкое: оливье.
const GOO: [Leg; 3] = [([-15.4, -1.0], 0.0), ([-12.0, -0.2], 0.0), ([-7.6, 0.2], 0.0)];
const BACK: [Leg; 8] = [([-17.9, 0.4], 0.0), ([-16.6, 5.2], 0.0), ([-15.4, 3.9], 0.0), ([-13.6, 3.7], 0.4), ([-12.1, 3.7], 0.4), ([-10.6, 3.7], 0.4), ([-9.1, 3.7], 0.6), ([-9.1, 0.8], 0.6)];

#[derive(Resource, Default)]
struct Pilot {
    leg: usize,
    leg_s: f32,
    hold: f32,
    said: f32,
    detour: bool,
}

pub fn build(app: &mut App) {
    app.init_resource::<Pilot>().add_systems(PreUpdate, steer.after(InputSystems).run_if(|c: Res<RunConfig>| c.get("pilot").is_some()));
}

fn steer(time: Res<Time>, cfg: Res<RunConfig>, h: Res<crate::hostess::Hostess>, game: Res<crate::play::Game>, s: Res<State>, mut p: ResMut<Pilot>, mut view: ResMut<View>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    if !s.ready || view.show || !game.on {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    // хозяйка рядом: замереть (а `caught` не замирает)
    if game.over || h.close() && cfg.get("pilot").as_deref() != Some("caught") {
        keys.release(KeyCode::KeyW);
        keys.release(KeyCode::Space);
        return;
    }
    p.leg_s += dt;
    p.said += dt;
    if p.said > 1.0 {
        p.said = 0.0;
        info!("pilot t={:.1} leg={} at={:.2?} up={:.2} v={:.1} ground={} size={:.2}", time.elapsed_secs(), p.leg, s.at.to_array(), s.up.y, s.speed.length(), s.grounded, s.grown);
    }
    let way: &[Leg] = match cfg.get("pilot").as_deref() {
        Some("lose") => &LOSE,
        Some("back") => &BACK,
        Some("goo") => &GOO,
        _ => &WAY,
    };
    let escape = way.len() == WAY.len();
    let Some((to, jump)) = way.get(p.leg) else {
        keys.release(KeyCode::KeyW);
        return;
    };
    // упёрся на полу (в дверь): отползти на открытое место и снова
    if escape && s.at.y < 1.5 && p.leg_s > 4.0 {
        (p.leg_s, p.detour) = (0.0, true);
    }
    // свалился со стола раньше срока: дальше по полу
    if escape && p.leg < FLOOR && s.at.y < 1.5 {
        (p.leg, p.leg_s) = (FLOOR, 0.0);
    }
    // сорвался с подарков: подъём сначала
    if !escape && p.leg > 3 && s.at.y < 0.9 && p.leg_s > 1.0 {
        (p.leg, p.leg_s, p.hold) = (2, 0.0, 0.7);
    }
    let to = if p.detour { &[24.9, 2.6] } else { to };
    let d = Vec2::from(*to) - s.at.xz();
    let yaw = f32::atan2(-d.x, -d.y);
    let turn = (yaw - view.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    view.yaw += turn * (1.0 - (-2.5 * dt).exp());
    if turn.abs() < 0.6 { keys.press(KeyCode::KeyW) } else { keys.release(KeyCode::KeyW) }
    // к краю подполз: сжаться и прыгнуть
    // застрял наверху: прыгать, пока не выберется
    let high = s.at.y > 1.5;
    if (high || !escape) && p.leg_s > 3.0 && p.hold >= 0.4 {
        (p.leg_s, p.hold) = (1.5, 0.0);
    }
    let jump = if escape && high && p.leg_s > 3.0 { jump.max(0.5) } else { *jump };
    if jump > 0.0 && p.hold < jump && p.leg_s > 0.5 && turn.abs() < 0.3 && s.grounded {
        p.hold += dt;
        keys.press(KeyCode::Space);
    } else {
        keys.release(KeyCode::Space);
    }
    // через дыру: заряжать стоя, иначе уползёт с края
    if jump >= 0.7 && p.hold < jump {
        keys.release(KeyCode::KeyW);
    }
    if d.length() < 0.55 || p.leg_s > 14.0 {
        info!("pilot leg {} {} after {:.1} s at {:.2?}", p.leg, if d.length() < 0.55 { "ok" } else { "GAVE UP" }, p.leg_s, s.at.to_array());
        (p.leg, p.leg_s, p.hold) = (p.leg + !p.detour as usize, 0.0, 0.0);
        p.detour = false;
    }
}
