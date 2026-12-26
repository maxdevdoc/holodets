//! Хозяйка. Время от времени идёт проверить стол: сначала шаги, потом дверь. Пока смотрит, холодец должен быть холодцом.
//! Шевельнулся: нарежет и уберёт в холодильник (сценка в трёх планах).
use crate::jelly::{HALF, Inside, Jelly, State};
use crate::kitchen::{Fridge, FridgeDoor, HerDoor, HerLight, Kit, ROOM, START, TABLE};
use crate::play::{Game, sfx};
use we::bevy::app::PostUpdate;
use we::bevy::asset::RenderAssetUsages;
use we::bevy::mesh::{Indices, PrimitiveTopology};
use we::bevy::transform::TransformSystems;
use we::prelude::*;

/// Порог её двери и места за ним.
pub const DOOR: Vec3 = Vec3::new(5.0, 0.0, -ROOM[1]);
const AWAY: Vec3 = Vec3::new(7.6, 0.0, -ROOM[1] - 2.0);
const BY: Vec3 = Vec3::new(6.0, 0.0, -ROOM[1] - 1.8);
const INSIDE: Vec3 = Vec3::new(5.1, 0.0, -ROOM[1] - 0.2);
/// Сколько идёт по коридору и сколько смотрит, с.
const STEPS: f32 = 3.2;
const LOOK: f32 = 3.8;
/// Метров в секунду в шаге модели, на масштаб 5.
const PACE: f32 = 6.2;
/// Удары ножа и конец сценки.
const CHOPS: [f32; 4] = [2.7, 3.35, 4.0, 4.65];
const TABLE_AT: f32 = 1.7;
const FRIDGE_AT: f32 = 6.0;
const SHUT: [f32; 2] = [7.6, 8.5];
const END: f32 = 9.6;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Phase {
    #[default]
    Away,
    Steps,
    Look,
    Leave,
    Caught,
}

#[derive(Resource)]
pub struct Hostess {
    pub phase: Phase,
    t: f32,
    /// До следующего прихода.
    next: f32,
    visits: u32,
    step: u32,
    chop: usize,
    shut: bool,
    /// Прыжок отпускали: новое нажатие пропускает сценку.
    free: bool,
    /// Приоткрыла дверь, 0..1.
    pub door: f32,
    /// Сценка кончилась.
    pub done: bool,
}

impl Hostess {
    pub fn looking(&self) -> bool {
        self.phase == Phase::Look
    }
    /// Пора замереть (для автопилота и пса).
    pub fn close(&self) -> bool {
        self.looking() || (self.phase == Phase::Steps && self.t > STEPS - 1.1)
    }
}

#[derive(Component)]
pub struct She;
/// Правая рука: за ней ходит нож.
#[derive(Component)]
pub struct Hand;
#[derive(Component)]
pub struct Knife;
/// Блюдо с нарезанным.
#[derive(Component)]
pub struct Served;
/// Ломтик: номер.
#[derive(Component)]
pub struct Slice(usize);

pub fn build(app: &mut App) {
    app.insert_resource(Hostess { phase: Phase::Away, t: 0.0, next: 9.0, visits: 0, step: 0, chop: 0, shut: false, free: false, door: 0.0, done: false })
        .add_systems(Update, (visit, leaf, cut).chain())
        .add_systems(PostUpdate, film.before(TransformSystems::Propagate));
}

/// Ставит хозяйку, нож и блюдо с ломтиками; до поры всё спрятано.
pub fn place(k: &mut Kit, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let she = k.c.spawn((She, Character::new("hostess.glb").clips("Idle", "Walk", "Walk", "Idle").speeds(PACE, PACE * 2.0).scaled(5.0), Transform::from_translation(AWAY), Visibility::Hidden)).id();
    k.c.spawn((Hand, BoneSocket::new("Bip01 R Hand"), ChildOf(she), Transform::default()));
    let knife = k.show("knife", Vec3::ZERO, 0.0);
    k.c.entity(knife).insert((Knife, Visibility::Hidden));
    let root = k.c.spawn((Served, Transform::from_translation(START), Visibility::Hidden)).id();
    let dish = k.show("dish", Vec3::ZERO, 0.0);
    k.c.entity(dish).insert(ChildOf(root));
    let aspic = mats.add(StandardMaterial { base_color: Color::srgba(0.72, 0.33, 0.06, 0.62), emissive: LinearRgba::rgb(0.03, 0.012, 0.003), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.08, reflectance: 0.8, ..default() });
    let n = CHOPS.len() + 1;
    let wide = 2.0 * HALF.z / n as f32;
    for i in 0..n {
        let z = -HALF.z + wide * (i as f32 + 0.5);
        let s = k.c.spawn((Slice(i), Mesh3d(meshes.add(slab(z - wide * 0.5, z + wide * 0.5))), MeshMaterial3d(aspic.clone()), Transform::from_xyz(0.0, 0.1 + HALF.y, z), Visibility::Inherited, ChildOf(root))).id();
        for (name, x, y, turn) in [("meat", -0.25, -0.15, 0.4f32), ("ring", 0.2, 0.05, 1.3), ("meat", 0.12, -0.25, 2.0)] {
            let m = k.show(name, Vec3::new(x + 0.05 * (i as f32 - 2.0), y, 0.0), turn + i as f32);
            k.c.entity(m).insert(ChildOf(s));
        }
    }
}

/// Кусок формы между двумя разрезами поперёк Z; начало координат посередине куска.
fn slab(z0: f32, z1: f32) -> Mesh {
    let (seg, rows) = (40usize, 7usize);
    let mid = (z0 + z1) * 0.5;
    let pw = |v: f32, e: f32| v.signum() * v.abs().powf(e);
    let ring = |z: f32| -> Vec<Vec3> {
        let wide = HALF.x * (1.0 - (z / HALF.z).powi(2).min(0.985)).sqrt().powf(0.7);
        (0..seg).map(|s| {
            let a = std::f32::consts::TAU * s as f32 / seg as f32;
            let y = pw(a.sin(), 0.5);
            Vec3::new(wide * pw(a.cos(), 0.6) * (1.0 - 0.07 * (y + 1.0)), HALF.y * y, z - mid)
        }).collect()
    };
    let (mut pos, mut idx): (Vec<Vec3>, Vec<u32>) = (vec![], vec![]);
    for r in 0..rows {
        pos.extend(ring(z0 + (z1 - z0) * r as f32 / (rows - 1) as f32));
    }
    for r in 0..rows - 1 {
        for s in 0..seg {
            let at = |r: usize, s: usize| (r * seg + s % seg) as u32;
            idx.extend([at(r, s), at(r, s + 1), at(r + 1, s), at(r, s + 1), at(r + 1, s + 1), at(r + 1, s)]);
        }
    }
    // срезы: свои вершины, чтобы край был острым
    for (z, front) in [(z0, false), (z1, true)] {
        let c = pos.len() as u32;
        pos.push(Vec3::new(0.0, 0.0, z - mid));
        pos.extend(ring(z));
        for s in 0..seg as u32 {
            let (a, b) = (c + 1 + s, c + 1 + (s + 1) % seg as u32);
            idx.extend(if front { [c, a, b] } else { [c, b, a] });
        }
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; pos.len()]);
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos.iter().map(|p| p.to_array()).collect::<Vec<_>>());
    m.insert_indices(Indices::U32(idx));
    m.compute_smooth_normals();
    m
}

fn walk(t: &mut Transform, c: &mut Character, to: Vec3, dt: f32) -> bool {
    let d = to - t.translation;
    if d.length() < 0.08 {
        c.speed = 0.0;
        return true;
    }
    c.speed = PACE * 0.8;
    t.translation += d.normalize() * (c.speed * dt).min(d.length());
    let yaw = f32::atan2(-d.x, -d.z);
    t.rotation = t.rotation.slerp(Quat::from_rotation_y(yaw), 1.0 - (-10.0 * dt).exp());
    false
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn visit(mut commands: Commands, time: Res<Time>, cfg: Res<RunConfig>, input: Res<WalkInput>, mut h: ResMut<Hostess>, mut s: ResMut<State>, mut game: ResMut<Game>, mut ui: ResMut<Ui>, mut she: Query<(&mut Transform, &mut Character, &mut Visibility), With<She>>) {
    let dt = time.delta_secs().min(0.05);
    let Some((mut t, mut c, mut vis)) = she.iter_mut().next() else { return };
    if dt <= 0.0 || h.phase == Phase::Caught || !game.on || (game.over && h.phase == Phase::Away) {
        return;
    }
    h.t += dt;
    // смотрит туда, где холодец
    let gaze = Quat::from_rotation_y(f32::atan2(INSIDE.x - s.at.x, INSIDE.z - s.at.z).clamp(-10.0, 10.0));
    match h.phase {
        Phase::Away => {
            if h.t > h.next && cfg.get("alone").is_none() {
                (h.phase, h.t, h.step) = (Phase::Steps, 0.0, 0);
                h.visits += 1;
                *vis = Visibility::Inherited;
                t.translation = AWAY;
                ui.toast(if h.visits == 1 { "Шаги в коридоре! Когда откроется дверь, замрите" } else { "Шаги…" }, 2.6);
            }
        }
        Phase::Steps => {
            // всё громче
            if h.t > 0.15 + h.step as f32 * 0.46 && h.step < 7 {
                let k = h.step as f32 / 6.0;
                sfx(&mut commands, &game, ["step1.wav", "step2.wav", "step3.wav", "step4.wav"][h.step as usize % 4], 0.12 + 0.5 * k * k + 0.1 * k, 0.94 + 0.03 * (h.step % 3) as f32);
                h.step += 1;
            }
            if h.t > STEPS - 0.7 {
                walk(&mut t, &mut c, BY, dt);
            }
            if h.t > STEPS {
                (h.phase, h.t) = (Phase::Look, 0.0);
                sfx(&mut commands, &game, "open.wav", 0.4, 1.0);
            }
        }
        Phase::Look => {
            h.door = (h.door + dt / 0.4).min(1.0);
            if h.t > 0.25 && walk(&mut t, &mut c, INSIDE, dt) {
                t.rotation = t.rotation.slerp(gaze, 1.0 - (-8.0 * dt).exp());
                if c.action.is_none() {
                    c.play("Look");
                }
            }
            // замер ли: смотрим на то, что делает игрок; по инерции доехать можно
            let moved = input.movement.length() > 0.15 || ui.held("jump") || s.jumped || s.at.x > ROOM[0] - 0.3;
            if h.t > 0.55 && moved && !game.over {
                (h.phase, h.t) = (Phase::Caught, 0.0);
                (game.over, s.held) = (true, true);
                c.play("Angry");
                // коридор светит в спину: лицу свой свет
                commands.spawn((PointLight { intensity: 170_000.0, range: 9.0, color: Color::srgb(1.0, 0.85, 0.68), ..default() }, Transform::from_translation(DOOR + Vec3::new(-1.5, 8.2, 4.0))));
                sfx(&mut commands, &game, "chime.wav", 0.4, 0.7);
                ["clock", "weight", "door", "charge", "fps"].map(|l| ui.hide(l));
                ui.toast("«Ага! Так вот кто тут ползает!»", 1.6);
            } else if h.t > LOOK {
                (h.phase, h.t) = (Phase::Leave, 0.0);
                c.stop();
                if h.visits <= 3 {
                    ui.toast(["«Показалось»", "«Дрожит чего-то… сквозняк»", "«Надо меньше шампанского»"][h.visits as usize - 1], 2.2);
                }
            }
        }
        Phase::Leave => {
            walk(&mut t, &mut c, BY, dt);
            if h.t > 0.5 {
                let was = h.door;
                h.door = (h.door - dt / 0.5).max(0.0);
                if was > 0.0 && h.door == 0.0 {
                    sfx(&mut commands, &game, "close.wav", 0.35, 1.0);
                }
            }
            if h.t > 1.3 {
                (h.phase, h.t) = (Phase::Away, 0.0);
                h.next = 11.0 + 7.0 * (h.visits as f32 * 2.4).sin().abs();
                *vis = Visibility::Hidden;
            }
        }
        Phase::Caught => {}
    }
}

/// Её дверь и свет из коридора.
fn leaf(h: Res<Hostess>, mut q: Query<&mut Transform, With<HerDoor>>, mut light: Query<&mut PointLight, With<HerLight>>) {
    let k = 1.0 - (1.0 - h.door) * (1.0 - h.door);
    if let (Some(mut t), Some(mut l)) = (q.iter_mut().next(), light.iter_mut().next()) {
        *t = HerDoor::at(k);
        l.intensity = 900_000.0 * k;
    }
}

/// Сценка: у двери, у стола, у холодильника.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn cut(
    mut commands: Commands,
    time: Res<Time>,
    mut h: ResMut<Hostess>,
    game: Res<Game>,
    mut ui: ResMut<Ui>,
    hide: Query<Entity, we::bevy::prelude::Or<(With<Jelly>, With<Inside>)>>,
    hand: Query<&GlobalTransform, With<Hand>>,
    mut she: Query<(&mut Transform, &mut Character, &mut Visibility), With<She>>,
    mut knife: Query<(&mut Transform, &mut Visibility), (With<Knife>, Without<She>)>,
    mut dish: Query<(&mut Transform, &mut Visibility), (With<Served>, Without<Knife>, Without<She>)>,
    mut slices: Query<(&Slice, &mut Transform), (Without<Served>, Without<Knife>, Without<She>)>,
    fridge: Query<&Transform, (With<Fridge>, Without<Slice>, Without<Served>, Without<Knife>, Without<She>, Without<FridgeDoor>)>,
    mut leaf: Query<&mut Transform, (With<FridgeDoor>, Without<Slice>, Without<Served>, Without<Knife>, Without<She>)>,
) {
    let dt = time.delta_secs().min(0.05);
    if h.phase != Phase::Caught || h.done {
        return;
    }
    let was = h.t;
    h.t += dt;
    let now = |at: f32| was < at && h.t >= at;
    let (Some((mut st, mut c, mut sv)), Some((mut kt, mut kv)), Some((mut dt_, mut dv)), Some(ft), Some(mut lt)) = (she.iter_mut().next(), knife.iter_mut().next(), dish.iter_mut().next(), fridge.iter().next(), leaf.iter_mut().next()) else { return };
    if h.t < TABLE_AT {
        st.translation = st.translation.lerp(INSIDE, 1.0 - (-5.0 * dt).exp());
        st.rotation = st.rotation.slerp(Quat::from_rotation_y(std::f32::consts::PI + 0.15), 1.0 - (-9.0 * dt).exp());
    }
    if now(TABLE_AT) {
        for e in &hide {
            commands.entity(e).insert(Visibility::Hidden);
        }
        *st = Transform::from_xyz(START.x - 2.8, 0.0, 0.1).with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2));
        c.speed = 0.0;
        c.play("Work");
        (*kv, *dv) = (Visibility::Inherited, Visibility::Inherited);
        *dt_ = Transform::from_translation(START);
    }
    if now(FRIDGE_AT) {
        (*kv, *sv) = (Visibility::Hidden, Visibility::Hidden);
        *dt_ = Transform::from_translation(ft.transform_point(Vec3::new(0.0, 2.86, 1.25))).with_scale(Vec3::splat(0.78));
        lt.rotation = Quat::from_rotation_y(1.9);
        commands.spawn((PointLight { intensity: 150_000.0, range: 7.0, color: Color::srgb(1.0, 0.93, 0.8), ..default() }, Transform::from_translation(ft.transform_point(Vec3::new(0.6, 6.2, 2.2)))));
    }
    let n = CHOPS.len();
    let wide = 2.0 * HALF.z / (n + 1) as f32;
    if h.t > TABLE_AT && h.t < FRIDGE_AT {
        // нож ходит за рукой по X, вниз и в сторону следующего разреза по удару
        let i = CHOPS.iter().position(|c| h.t < *c + 0.2).unwrap_or(n - 1);
        let k = 1.0 - ((h.t - CHOPS[i]).abs() / 0.24).min(1.0);
        let k = k * k * (3.0 - 2.0 * k);
        let z = HALF.z - wide * (i + 1) as f32;
        let grip = hand.iter().next().map_or(START, |g| g.translation());
        let x = grip.x.clamp(START.x - 1.7, START.x - 0.8);
        let to = Vec3::new(x, TABLE + 1.45 - 1.15 * k, START.z + z);
        kt.translation = if h.t - dt <= TABLE_AT { to } else { kt.translation.lerp(to, 1.0 - (-22.0 * dt).exp()) };
        kt.rotation = Quat::from_rotation_z(0.3 * (1.0 - k) - 0.05);
        if h.chop < n && h.t > CHOPS[h.chop] {
            h.chop += 1;
            sfx(&mut commands, &game, "chop.wav", 0.4, 0.95 + 0.04 * h.chop as f32);
            sfx(&mut commands, &game, "splat.wav", 0.12, 1.5);
        }
    }
    // отрезанные ломтики отваливаются и дрожат
    for (Slice(i), mut t) in &mut slices {
        let from_end = n - i;
        let base = -HALF.z + wide * (*i as f32 + 0.5);
        let cut_at = if from_end < n { CHOPS[from_end] } else { CHOPS[n - 1] };
        let a = ((h.t - cut_at) / 0.35).clamp(0.0, 1.0) * f32::from(from_end < n);
        let a = a * a * (3.0 - 2.0 * a);
        let shake = if h.t > cut_at { (-(h.t - cut_at) * 3.0).exp() * ((h.t - cut_at) * 26.0).sin() } else { 0.0 };
        t.translation = Vec3::new(0.0, 0.1 + HALF.y - 0.03 * a, base + 0.07 * a * (*i as f32));
        t.rotation = Quat::from_rotation_x(0.16 * a + 0.05 * shake);
        t.scale = Vec3::new(1.0 + 0.03 * shake, 1.0 - 0.05 * shake, 1.0);
    }
    if h.t > FRIDGE_AT {
        let k = ((h.t - SHUT[0]) / (SHUT[1] - SHUT[0])).clamp(0.0, 1.0);
        lt.rotation = Quat::from_rotation_y(1.9 * (1.0 - k * k));
        if k >= 1.0 && !h.shut {
            h.shut = true;
            sfx(&mut commands, &game, "fridge.wav", 0.6, 0.9);
        }
    }
    // прыжок или «Прыг» пропускает
    h.free |= !ui.held("jump");
    if h.t > END || (h.t > 1.0 && h.free && ui.held("jump")) {
        h.done = true;
    }
}

/// Камера сценки: поверх камеры игрока.
fn film(time: Res<Time>, h: Res<Hostess>, s: Res<State>, game: Res<Game>, mut turn: Local<(f32, bool)>, she: Query<&Transform, (With<She>, Without<WalkerCamera>)>, fridge: Query<&Transform, (With<Fridge>, Without<WalkerCamera>)>, mut cam: Query<&mut Transform, With<WalkerCamera>>) {
    let (Some(mut c), Some(w), Some(f)) = (cam.iter_mut().next(), she.iter().next(), fridge.iter().next()) else { return };
    if h.phase != Phase::Caught {
        // дверь скрипнула, а её не видно: камера сама оборачивается к ней и потом возвращается
        let now = !game.over && (h.looking() || h.phase == Phase::Steps && h.t > STEPS - 0.4);
        let face = DOOR + Vec3::Y * 5.6;
        if now && turn.0 == 0.0 {
            let d = (face - c.translation).normalize();
            turn.1 = c.forward().dot(d) < 0.95 || face.distance(c.translation) > 16.0;
        }
        turn.0 = (turn.0 + if now && turn.1 { 1.0 } else { -1.0 } * time.delta_secs() / 0.45).clamp(0.0, 1.0);
        if turn.0 > 0.0 {
            let k = turn.0 * turn.0 * (3.0 - 2.0 * turn.0);
            let away = (s.at - DOOR).with_y(0.0).normalize_or(Vec3::Z);
            // из-под стола двери не видно: тогда поверх него
            let up = if s.at.y > TABLE { s.at.y + 2.3 } else { 6.6 };
            let eye = s.at + away * 4.6;
            let eye = Vec3::new(eye.x.clamp(0.7 - ROOM[0], ROOM[0] - 0.7), up, eye.z.clamp(0.7 - ROOM[1], ROOM[1] - 0.7));
            let to = Transform::from_translation(eye).looking_at(face.lerp(s.at, 0.3), Vec3::Y);
            c.translation = c.translation.lerp(to.translation, k);
            c.rotation = c.rotation.slerp(to.rotation, k);
        }
        return;
    }
    let s = w;
    let (from, to) = if h.t < TABLE_AT {
        let face = s.translation + Vec3::Y * 7.6;
        (face + Vec3::new(-1.6, 0.1, 7.5 - 1.6 * h.t), face)
    } else if h.t < FRIDGE_AT {
        let k = (h.t - TABLE_AT) / (FRIDGE_AT - TABLE_AT);
        (START + Vec3::new(3.6 - 0.9 * k, 2.6, 2.6 - 0.5 * k), START + Vec3::new(-0.5, 0.95, 0.0))
    } else {
        let k = ((h.t - FRIDGE_AT) / 2.0).min(1.0);
        (f.transform_point(Vec3::new(-2.6, 5.4, 9.2 - 0.9 * k)), f.transform_point(Vec3::new(0.3, 3.9, 0.8)))
    };
    *c = Transform::from_translation(from).looking_at(to, Vec3::Y);
}
