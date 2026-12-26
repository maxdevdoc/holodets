//! Пролёт перед игрой: пёс внизу, колбаса на краю стола, дверь наружу и дверь хозяйки. Прыжок пропускает.
use crate::dog::{Dog, Lure};
use crate::hostess;
use crate::jelly::{State, View};
use crate::kitchen::{EXIT, TABLE, TABLES};
use crate::play::{Game, sfx};
use we::bevy::app::PostUpdate;
use we::bevy::transform::TransformSystems;
use we::prelude::*;

/// Начала планов и конец, с.
const CUTS: [f32; 5] = [0.0, 3.6, 7.0, 11.0, 14.0];

#[derive(Resource, Default)]
pub struct Intro {
    t: f32,
    pub on: bool,
    shot: usize,
    /// Кнопка «Сбежать» тоже может быть пробелом: ждём, пока отпустят.
    free: bool,
}

pub fn build(app: &mut App) {
    app.init_resource::<Intro>().add_systems(Update, tell).add_systems(PostUpdate, fly.before(TransformSystems::Propagate));
}

fn tell(mut commands: Commands, time: Res<Time>, mut i: ResMut<Intro>, mut game: ResMut<Game>, mut ui: ResMut<Ui>, mut view: ResMut<View>) {
    if !i.on {
        return;
    }
    i.t += time.delta_secs().min(0.05);
    let lines = ["Внизу пёс. Всё, что упало на пол, его", "Столкните ему колбасу: пока жуёт, ему не до вас", "Выход в конце второго стола. Между столами мостик из подарков", "А отсюда заглядывает хозяйка. Услышали шаги, замрите"];
    if i.shot < lines.len() && i.t >= CUTS[i.shot] {
        ui.toast(lines[i.shot], CUTS[i.shot + 1] - CUTS[i.shot] - 0.2);
        match i.shot {
            0 => sfx(&mut commands, &game, "bark.wav", 0.25, 1.0),
            3 => sfx(&mut commands, &game, "step1.wav", 0.35, 1.0),
            _ => {}
        }
        i.shot += 1;
    }
    let held = ui.held("jump");
    i.free |= !held;
    if i.t > CUTS[4] || (i.t > 0.6 && i.free && held) {
        i.on = false;
        game.on = true;
        view.behind();
        ui.toast("Сначала поесть, потом бежать", 3.0);
    }
}

fn fly(i: Res<Intro>, s: Res<State>, dog: Query<&Transform, (With<Dog>, Without<WalkerCamera>)>, lure: Query<&Transform, (With<Lure>, Without<WalkerCamera>, Without<Dog>)>, mut cam: Query<&mut Transform, With<WalkerCamera>>) {
    let (true, Some(mut c)) = (i.on, cam.iter_mut().next()) else { return };
    let shot = i.shot.max(1) - 1;
    let k = ((i.t - CUTS[shot]) / (CUTS[shot + 1] - CUTS[shot])).clamp(0.0, 1.0);
    let ease = k * k * (3.0 - 2.0 * k);
    let (from, to) = match shot {
        0 => {
            // с морды, чуть сбоку, но не дальше стены
            let (d, turn) = dog.iter().next().map_or((s.at.with_y(0.0), Quat::IDENTITY), |t| (t.translation, t.rotation));
            let ahead = (turn * Vec3::NEG_Z).x.signum();
            (d + Vec3::new(ahead * (4.7 - 0.7 * ease), 1.3 + 0.5 * ease, 1.9), d + Vec3::Y * 1.25)
        }
        1 => {
            // ближайшая к холодцу колбаса, за ней внизу пол
            let l = lure.iter().map(|t| t.translation).min_by(|a, b| a.distance(s.at).total_cmp(&b.distance(s.at))).unwrap_or(s.at);
            (l + Vec3::new(-2.6 + 0.8 * ease, 1.7 + 0.3 * ease, -1.5), l + Vec3::new(0.2, -0.3 - 0.8 * ease, 0.9))
        }
        2 => {
            let x = TABLES[0][0] + 6.0 + (TABLES[1][1] - 8.0 - TABLES[0][0]) * ease;
            (Vec3::new(x, TABLE + 3.4, 0.9 - 0.9 * ease), Vec3::new(x + 7.0, TABLE - 0.6 - 0.8 * ease, 3.0 * ease * ease).lerp(EXIT + Vec3::Y * 4.0, ease * ease * 0.8))
        }
        _ => (hostess::DOOR + Vec3::new(-3.4 + 1.0 * ease, 5.4, 9.5 - 1.8 * ease), hostess::DOOR + Vec3::Y * 4.8),
    };
    *c = Transform::from_translation(from).looking_at(to, Vec3::Y);
}
