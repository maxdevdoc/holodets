//! Вляпаться: большой торт и гора оливье. Внутри холодец тонет и еле ползёт, а потом долго в креме: скользкий, и еда к нему не липнет.
use crate::jelly::State;
use crate::kitchen::{CANDLES, TABLE};
use crate::play::{Game, sfx};
use we::prelude::*;

#[derive(Component)]
pub struct Goo {
    pub r: f32,
    /// Высота над столом.
    pub top: f32,
    /// Чем испачкает.
    pub colour: [f32; 3],
    pub line: &'static str,
    /// Насколько примят, 0..1.
    pub flat: f32,
}

pub fn build(app: &mut App) {
    app.add_systems(Update, (wade, melt).before(crate::play::absorb));
}

#[allow(clippy::too_many_arguments)]
fn wade(mut commands: Commands, time: Res<Time>, mut s: ResMut<State>, mut game: ResMut<Game>, mut ui: ResMut<Ui>, mut q: Query<(&mut Goo, &mut Transform), (Without<Walker>, Without<Mover>)>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut blob: Local<Option<Handle<Mesh>>>) {
    let dt = time.delta_secs().min(0.05);
    if !s.ready || dt <= 0.0 {
        return;
    }
    let was = s.goo;
    s.goo = 0.0;
    for (mut g, mut t) in &mut q {
        let d = s.at.xz().distance(t.translation.xz());
        if d > g.r + 0.6 * s.grown || s.at.y > TABLE + g.top + 0.55 * s.grown || s.at.y < TABLE {
            continue;
        }
        let deep = ((g.r + 0.45 * s.grown - d) / 0.6).clamp(0.0, 1.0);
        s.goo = s.goo.max(deep);
        if deep < 0.15 {
            continue;
        }
        g.flat = (g.flat + dt * 0.25 * deep).min(1.0);
        t.scale.y = 1.0 - 0.3 * g.flat;
        s.mess = (s.mess + dt * 2.5 * deep).min(1.0);
        s.mess_colour = g.colour;
        if was < 0.15 {
            sfx(&mut commands, &game, "splat.wav", 0.45, 0.8);
            game.stuck += 1;
            ui.toast(g.line, 3.0);
            // брызги вокруг
            let ball = blob.get_or_insert_with(|| meshes.add(Sphere::new(0.12).mesh().uv(14, 9))).clone();
            let mat = mats.add(StandardMaterial { base_color: Color::srgb(g.colour[0], g.colour[1], g.colour[2]), perceptual_roughness: 0.35, ..default() });
            let from = (s.at.xz() - t.translation.xz()).to_angle();
            for i in 0..11 {
                let r = |k: f32| ((i as f32 * 7.3 + k + game.stuck as f32) * 12.9898).sin() * 43758.547 % 1.0;
                let a = from + r(1.0) * 1.1;
                let p = t.translation.xz() + Vec2::from_angle(a) * (g.r + 0.45 + 0.5 * r(2.0).abs());
                if p.y.abs() > 2.4 {
                    continue;
                }
                let k = 0.35 + 0.8 * r(3.0).abs();
                commands.spawn((Mesh3d(ball.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(p.x, TABLE + 0.02, p.y).with_scale(Vec3::new(k, k * 0.4, k * 0.8)).with_rotation(Quat::from_rotation_y(a))));
            }
        }
    }
    if s.goo < 0.15 {
        s.mess = (s.mess - dt / 7.0).max(0.0);
    }
}

/// У свечи холодец тает: стоять рядом нельзя, проскочить можно.
fn melt(mut commands: Commands, time: Res<Time>, s: Res<State>, h: Res<crate::hostess::Hostess>, mut game: ResMut<Game>, mut ui: ResMut<Ui>, mut hot: Local<f32>) {
    let dt = time.delta_secs().min(0.05);
    // хозяйка рядом: замерли у свечи не по своей воле
    if !game.on || game.over || s.at.y < TABLE || h.close() {
        return;
    }
    let near = CANDLES.iter().map(|c| s.at.xz().distance(Vec2::from(*c)) - 0.62 * s.grown).fold(f32::MAX, f32::min);
    if near > 0.55 {
        *hot = (*hot - dt).max(0.0);
        return;
    }
    if *hot <= 0.0 {
        ui.toast("Горячо! Вы таете", 2.0);
        sfx(&mut commands, &game, "slurp.wav", 0.35, 0.55);
        *hot = 3.0;
    }
    game.kg = (game.kg - 0.3 * dt).max(0.0);
}
