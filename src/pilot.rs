//! `?pilot=1`: игра играет сама, нажимая те же клавиши, что и человек. Так проверяется, что из кухни можно сбежать.
use crate::jelly::{State, View};
use we::bevy::app::PreUpdate;
use we::bevy::input::InputSystems;
use we::bevy::log::info;
use we::prelude::*;

/// Куда ползти: точка на полу или столе и надо ли перед этим прыгнуть (длительность сжатия, с).
const WAY: [([f32; 2], f32); 8] = [([-0.3, -0.5], 0.0), ([1.7, -0.9], 0.0), ([3.0, 0.6], 0.0), ([5.4, 0.4], 0.3), ([6.4, 2.6], 0.12), ([7.6, 3.6], 0.0), ([8.4, 4.9], 0.0), ([12.0, 5.0], 0.0)];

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

fn steer(time: Res<Time>, s: Res<State>, mut p: ResMut<Pilot>, mut view: ResMut<View>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    if !s.ready || view.show {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    p.leg_s += dt;
    p.said += dt;
    if p.said > 1.0 {
        p.said = 0.0;
        info!("pilot t={:.1} leg={} at={:.2?} up={:.2} v={:.1} ground={} size={:.2}", time.elapsed_secs(), p.leg, s.at.to_array(), s.up.y, s.speed.length(), s.grounded, s.grown);
    }
    let Some((to, jump)) = WAY.get(p.leg) else {
        keys.release(KeyCode::KeyW);
        return;
    };
    // упёрся на полу (в дверь): отползти на открытое место и снова
    if s.at.y < 1.5 && p.leg_s > 4.0 {
        (p.leg_s, p.detour) = (0.0, true);
    }
    // свалился со стола раньше срока: дальше по полу
    if s.at.y < 3.9 && p.leg < 3 {
        (p.leg, p.leg_s) = (3, 0.0);
    }
    let to = if p.detour { &[6.2, 3.6] } else { to };
    let d = Vec2::from(*to) - s.at.xz();
    let yaw = f32::atan2(-d.x, -d.y);
    let turn = (yaw - view.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    view.yaw += turn * (1.0 - (-2.5 * dt).exp());
    if turn.abs() < 0.6 { keys.press(KeyCode::KeyW) } else { keys.release(KeyCode::KeyW) }
    // к краю подполз: сжаться и прыгнуть
    // застрял наверху: прыгать, пока не выберется
    let high = s.at.y > 1.5;
    if high && p.leg_s > 3.0 && p.hold >= 0.5 {
        (p.leg_s, p.hold) = (1.5, 0.0);
    }
    let jump = if high && p.leg_s > 3.0 { 0.5 } else { *jump };
    if jump > 0.0 && p.hold < jump && p.leg_s > 0.5 && turn.abs() < 0.3 && s.grounded {
        p.hold += dt;
        keys.press(KeyCode::Space);
    } else {
        keys.release(KeyCode::Space);
    }
    if d.length() < 0.55 || p.leg_s > 14.0 {
        info!("pilot leg {} {} after {:.1} s at {:.2?}", p.leg, if d.length() < 0.55 { "ok" } else { "GAVE UP" }, p.leg_s, s.at.to_array());
        (p.leg, p.leg_s, p.hold) = (p.leg + !p.detour as usize, 0.0, 0.0);
        p.detour = false;
    }
}
