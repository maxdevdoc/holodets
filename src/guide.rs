//! Подсказки прямо в мире: куда ползти, если упал со стола, и откуда сейчас выглянет хозяйка. И «что под капотом».
use crate::hostess::{DOOR, Hostess, Phase};
use crate::jelly::{HALF, State, View};
use crate::kitchen::{EXIT, STAIRS, STEP, TABLE};
use crate::play::{Game, NEED, weight};
use we::advanced::{ClusterSettings, ClusterStats};
use we::prelude::*;

/// Стрелка над целью и точки дорожки к ней.
#[derive(Component)]
pub struct Pointer;
#[derive(Component)]
struct Dot(usize);

#[derive(Resource, Default)]
struct Guide {
    /// Упал и ещё не вернулся на стол.
    down: bool,
}

/// Цветные кластеры и счётчики.
#[derive(Resource, Default)]
pub struct Hood(pub bool);

pub fn build(app: &mut App) {
    app.init_resource::<Guide>().insert_resource(Hood(false)).add_systems(Startup, place).add_systems(Update, (lead, footsteps, hood).after(crate::play::absorb));
}

fn place(mut commands: Commands, cfg: Res<RunConfig>, mut hood: ResMut<Hood>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    hood.0 = cfg.get("hood").is_some();
    let gold = mats.add(StandardMaterial { base_color: Color::srgb(0.9, 0.55, 0.1), emissive: LinearRgba::rgb(1.1, 0.42, 0.03), ..default() });
    commands.spawn((Pointer, Mesh3d(meshes.add(we::bevy::prelude::Cone { radius: 0.34, height: 0.75 })), MeshMaterial3d(gold.clone()), NotShadowCaster, Visibility::Hidden, Transform::default()));
    let dot = meshes.add(Cylinder::new(0.11, 0.02));
    for i in 0..DOTS {
        commands.spawn((Dot(i), Mesh3d(dot.clone()), MeshMaterial3d(gold.clone()), NotShadowCaster, Visibility::Hidden, Transform::default()));
    }
}
const DOTS: usize = 9;

/// Верх ступеньки `i`; четвёртая и дальше = стол у верхней ступеньки.
fn step(stair: usize, i: usize) -> Vec3 {
    let [x, z, dir] = STAIRS[stair];
    if i > 3 { Vec3::new(x + 3.0 * STEP[0] * dir, TABLE, 1.5) } else { Vec3::new(x + i as f32 * STEP[0] * dir, (i + 1) as f32 * STEP[1], z) }
}

/// Следующая точка подъёма для того, кто сейчас в `at`, с подошвой на высоте `foot`.
pub fn climb(at: Vec3, foot: f32) -> Vec3 {
    let far = |k: usize| (0..4).map(|i| step(k, i).xz().distance(at.xz())).fold(f32::MAX, f32::min);
    let k = if far(0) < far(1) { 0 } else { 1 };
    if far(k) > 1.4 {
        return step(k, 0);
    }
    step(k, (0..4).take_while(|i| foot > (i + 1) as f32 * STEP[1] - 0.2).count())
}

/// Стрелка к точке относительно взгляда.
pub fn arrow(to: Vec2, yaw: f32) -> &'static str {
    let a = (f32::atan2(-to.x, -to.y) - yaw).rem_euclid(std::f32::consts::TAU);
    ["↑", "↖", "←", "↙", "↓", "↘", "→", "↗"][((a / (std::f32::consts::TAU / 8.0)).round() as usize) % 8]
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn lead(time: Res<Time>, s: Res<State>, view: Res<View>, h: Res<Hostess>, game: Res<Game>, mut g: ResMut<Guide>, mut ui: ResMut<Ui>, mut cone: Query<(&mut Transform, &mut Visibility), (With<Pointer>, Without<Dot>, Without<Walker>, Without<Mover>)>, mut dots: Query<(&Dot, &mut Transform, &mut Visibility), (Without<Pointer>, Without<Walker>, Without<Mover>)>) {
    let Some((mut c, mut seen)) = cone.iter_mut().next() else { return };
    let foot = s.at.y - HALF.y * s.grown;
    let heavy = weight(&game) >= NEED;
    let live = game.on && !game.over && s.ready;
    if live && s.at.y < 1.5 && !g.down {
        g.down = true;
        ui.toast(if heavy { "Пол! Веса хватит, ползите к двери. Пёс рядом" } else { "Пол! Дверь вам пока не выдавить: мало веса.\nПо стрелкам к подаркам и обратно на стол" }, 4.0);
    }
    if foot > TABLE - 0.35 {
        g.down = false;
    }
    let to = if heavy { Vec3::new(EXIT.x - 1.2, 1.2, 5.0) } else { climb(s.at, foot) };
    let on = live && g.down && !h.looking();
    *seen = if on { Visibility::Inherited } else { Visibility::Hidden };
    let t = time.elapsed_secs();
    // остриём вниз
    *c = Transform::from_translation(to + Vec3::Y * (1.5 + 0.16 * (t * 4.0).sin())).with_rotation(Quat::from_rotation_y(t * 1.5) * Quat::from_rotation_x(std::f32::consts::PI));
    let way = (to - s.at).xz();
    let (len, dir) = (way.length(), way.normalize_or_zero());
    for (Dot(i), mut d, mut v) in &mut dots {
        // бегут к цели
        let at = 1.2 + (*i as f32 + (t * 1.6).fract()) * 0.8;
        let show = on && foot < 0.5 && at < len;
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
        let p = s.at.xz() + dir * at;
        d.translation = Vec3::new(p.x, 0.03, p.y);
    }
    if live {
        let far = |p: Vec3| format!("{} {:.1} м", arrow((p - s.at).xz(), view.yaw), (p - s.at).xz().length() * 0.2);
        if g.down && !heavy {
            ui.label("door", Anchor::TopLeft, &format!("Обратно на стол {}", far(to)));
        } else {
            ui.label("door", Anchor::TopLeft, &format!("Дверь {}", far(EXIT)));
        }
    } else {
        ui.hide("door");
    }
}

/// Шаги слышно, а дверь может быть за спиной: сказать, где она.
fn footsteps(s: Res<State>, view: Res<View>, h: Res<Hostess>, game: Res<Game>, mut ui: ResMut<Ui>) {
    match h.phase {
        Phase::Steps if !game.over => ui.label("she", Anchor::Top, &format!("Шаги за дверью {}", arrow((DOOR - s.at).xz(), view.yaw))),
        Phase::Look if !game.over => ui.label("she", Anchor::Top, "Не шевелитесь!"),
        _ => ui.hide("she"),
    }
}

fn hood(time: Res<Time<we::bevy::time::Real>>, hood: Res<Hood>, mut set: ResMut<ClusterSettings>, stats: Res<ClusterStats>, mut ui: ResMut<Ui>, mut acc: Local<(f32, u32)>) {
    if set.debug_cluster_colors != hood.0 {
        set.debug_cluster_colors = hood.0;
    }
    if !hood.0 {
        ui.hide("hood");
        return;
    }
    acc.0 += time.delta_secs();
    acc.1 += 1;
    if acc.0 > 0.5 {
        let m = |n: u64| format!("{:.2}", n as f64 / 1e6).replace('.', ",");
        ui.label("hood", Anchor::BottomLeft, &format!("Каждый цвет: кластер, деталь подбирает видеокарта\nВ сцене {} млн треугольников\nРисуется {} млн, {} кластеров\n{:.0} к/с", m(stats.source_triangles), m(stats.triangles_drawn), stats.clusters_drawn, acc.1 as f32 / acc.0));
        *acc = (0.0, 0);
    }
}
