//! Тело холодца. Физика мягкого тела в движке; здесь то, что делает его живым: он ползёт короткими шлепками,
//! сжимается перед прыжком, старается стоять макушкой вверх и растёт от съеденного.
use we::advanced::{GovernedCamera, Physics, PhysicsSet, ScaledCamera, SoftBody, WeSet};
use we::bevy::asset::RenderAssetUsages;
use we::bevy::mesh::{Indices, PrimitiveTopology};
use we::prelude::*;
use we_physics::world::SoftSlot;
use we_physics::xpbd::Embedding;

/// Половины размеров формы, из которой его вытряхнули.
pub const HALF: Vec3 = Vec3::new(0.62, 0.42, 0.62);

/// Взгляд вдоль стола, к двери.
const START_YAW: f32 = 4.66;

#[derive(Component)]
pub struct Jelly;

/// Посуда и еда: камеру не прижимает.
#[derive(Component)]
pub struct Small;

/// Что прилипло или впиталось: держится за решётку тела и трясётся вместе с ним.
#[derive(Component)]
pub struct Inside {
    /// Место в форме, доли от `HALF` (-1..1).
    pub at: Vec3,
    pub turn: Quat,
    /// Откуда втягивается: доля пути и место в мире.
    pub pull: f32,
    pub from: Vec3,
    /// Своё (начинка): растёт вместе с телом.
    pub own: bool,
}

#[derive(Resource, Default)]
pub struct State {
    pub at: Vec3,
    pub speed: Vec3,
    pub up: Vec3,
    pub grounded: bool,
    /// 1 = как из формы.
    pub grown: f32,
    /// Заряд прыжка 0..1.
    pub charge: f32,
    pub ready: bool,
    /// Удары за этот кадр: шлепок ползания, приземление (скорость), прыжок.
    pub crawled: bool,
    pub landed: f32,
    pub jumped: bool,
    pub airborne_s: f32,
    /// Стоит в торте или салате (0..1) и насколько после этого в креме.
    pub goo: f32,
    pub mess: f32,
    pub mess_colour: [f32; 3],
    /// Не слушается игрока: попался.
    pub held: bool,
    beat: f32,
    /// Откуда был прошлый шлепок и сколько подряд не продвинули: упёрся в тарелку, значит шлёпать выше.
    beat_at: Vec3,
    jam: f32,
    turn: Quat,
    was_down: f32,
}

#[derive(Resource)]
pub struct View {
    pub yaw: f32,
    pub pitch: f32,
    distance: f32,
    target: Vec3,
    idle: f32,
    /// Титул: камера облетает героя.
    pub show: bool,
    back: f32,
}

impl View {
    /// Сразу за спину, без облёта.
    pub fn behind(&mut self) {
        (self.yaw, self.pitch, self.back, self.distance) = (START_YAW, -0.42, 1.0, 4.6);
    }
}

pub fn build(app: &mut App) {
    app.insert_resource(State { grown: 1.0, turn: Quat::IDENTITY, up: Vec3::Y, ..default() })
        .insert_resource(View { yaw: START_YAW, pitch: -0.42, distance: 4.6, target: crate::kitchen::START, idle: 0.0, show: false, back: 1.0 })
        .add_systems(Startup, camera)
        .add_systems(Update, (feel, drive).chain().after(WeSet::Player).before(PhysicsSet::Step).after(PhysicsSet::Sync))
        .add_systems(Update, (carry, look, tint).chain().after(PhysicsSet::Writeback));
}

/// Форма для холодца: круглая, с желобками, кверху уже.
pub fn mould(half: Vec3) -> Mesh {
    let (rings, seg) = (22usize, 56usize);
    let mut pos: Vec<[f32; 3]> = vec![[0.0, half.y, 0.0]];
    for r in 1..rings {
        let a = std::f32::consts::PI * r as f32 / rings as f32;
        let pw = |v: f32, e: f32| v.signum() * v.abs().powf(e);
        let (y, rad) = (pw(a.cos(), 0.55), pw(a.sin(), 0.5));
        for s in 0..seg {
            let b = std::f32::consts::TAU * s as f32 / seg as f32;
            let flute = 1.0 - 0.045 * (0.5 + 0.5 * (b * 14.0).cos()) * rad;
            let taper = 1.0 - 0.13 * (y * 0.5 + 0.5);
            pos.push([half.x * rad * taper * flute * b.cos(), half.y * y, half.z * rad * taper * flute * b.sin()]);
        }
    }
    pos.push([0.0, -half.y, 0.0]);
    let at = |r: usize, s: usize| (1 + (r - 1) * seg + s % seg) as u32;
    let mut idx: Vec<u32> = vec![];
    for s in 0..seg {
        idx.extend([0, at(1, s + 1), at(1, s)]);
        idx.extend([pos.len() as u32 - 1, at(rings - 1, s), at(rings - 1, s + 1)]);
        for r in 1..rings - 1 {
            idx.extend([at(r, s), at(r, s + 1), at(r + 1, s), at(r, s + 1), at(r + 1, s + 1), at(r + 1, s)]);
        }
    }
    let n = pos.len();
    let uv = vec![[0.0f32; 2]; n];
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; n]);
    m.insert_indices(Indices::U32(idx));
    m.compute_smooth_normals();
    m
}

fn camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(we::bevy::prelude::PerspectiveProjection { fov: 0.95, near: 0.05, far: 120.0, ..default() }),
        Transform::from_xyz(4.0, 7.0, 4.0).looking_at(Vec3::new(0.0, 4.0, 0.0), Vec3::Y),
        WalkerCamera,
        GovernedCamera,
        ScaledCamera,
    ));
}

/// Узлы решётки идут x, y, z; восемь узлов ячейки и веса для точки формы (-1..1).
fn cell(body: &SoftBody, at: Vec3) -> [(usize, f32); 8] {
    let n = body.cells.map(|c| c as usize);
    let f = (at.clamp(Vec3::NEG_ONE, Vec3::ONE) * 0.5 + 0.5) * Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32);
    let c: [usize; 3] = std::array::from_fn(|k| (f[k] as usize).min(n[k] - 1));
    let t = f - Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32);
    std::array::from_fn(|b| {
        let d = [b & 1, (b >> 1) & 1, (b >> 2) & 1];
        let id = ((c[2] + d[2]) * (n[1] + 1) + c[1] + d[1]) * (n[0] + 1) + c[0] + d[0];
        (id, (0..3).map(|k| if d[k] == 1 { t[k] } else { 1.0 - t[k] }).product())
    })
}

pub fn point(body: &SoftBody, at: Vec3, alpha: f32) -> Vec3 {
    cell(body, at).iter().map(|(i, w)| body.x_last[*i].lerp(body.x[*i], alpha) * *w).sum()
}

/// Съеденное: тело становится больше в `by` раз, а место `at` тяжелее на `mass`.
pub fn grow(body: &mut SoftBody, by: f32, at: Vec3, mass: f32) {
    let (l, v) = (by, by * by * by);
    body.edges.iter_mut().for_each(|e| (e.rest, e.rest0, e.compliance) = (e.rest * l, e.rest0 * l, e.compliance / l));
    body.tets.iter_mut().for_each(|t| (t.rest, t.rest0) = (t.rest * v, t.rest0 * v));
    body.rest_local.iter_mut().for_each(|p| *p *= l);
    body.m.iter_mut().for_each(|m| *m *= v);
    for (i, w) in cell(body, at) {
        body.m[i] += mass * w;
    }
    body.w = body.m.iter().map(|m| 1.0 / m).collect();
    body.mass = body.m.iter().sum();
    body.wake();
}

/// Стоит ли: под самыми нижними узлами решётки сразу что-то твёрдое (боком он лежит или как поставили, неважно).
fn feel(rays: Rays, phys: Res<Physics>, mut s: ResMut<State>, jelly: Query<Entity, With<Jelly>>) {
    let Some(body) = jelly.iter().next().and_then(|e| phys.soft_body(e)) else { return };
    let mut low: Vec<Vec3> = body.x.clone();
    low.sort_by(|a, b| a.y.total_cmp(&b.y));
    // застрял и не падает: тоже опора, иначе не выбраться
    let stuck = s.airborne_s > 0.25 && s.speed.length() < 0.8;
    s.grounded = stuck || low.iter().step_by(3).take(5).any(|p| rays.cast(*p + Vec3::Y * 0.08, Vec3::NEG_Y, 0.2).is_some());
}

/// Живость: добавка к скоростям частиц перед шагом физики.
fn drive(time: Res<Time>, input: Res<WalkInput>, ui: Res<Ui>, view: Res<View>, mut s: ResMut<State>, mut phys: ResMut<Physics>, q: Query<Entity, With<Jelly>>) {
    let dt = time.delta_secs().min(0.05);
    s.crawled = false;
    s.landed = 0.0;
    s.jumped = false;
    let Some(me) = q.iter().next() else { return };
    let Some(body) = phys.soft.iter_mut().flatten().find(|b| b.entity == me).map(|b| &mut b.body) else { return };
    let n = body.x.len();
    let mass: f32 = body.m.iter().sum();
    let c = body.centroid();
    let vc = (0..n).map(|i| body.v[i] * body.m[i]).sum::<Vec3>() / mass;
    // как повёрнута решётка: её оси в мире
    let mid = body.rest_local.iter().sum::<Vec3>() / n as f32;
    let (mut ay, mut az) = (Vec3::ZERO, Vec3::ZERO);
    let (mut spin, mut inertia) = (Vec3::ZERO, 1e-6);
    for i in 0..n {
        let (l, r) = (body.rest_local[i] - mid, body.x[i] - c);
        ay += r * l.y;
        az += r * l.z;
        spin += r.cross(body.v[i] - vc);
        inertia += r.length_squared();
    }
    spin *= 1.5 / inertia;
    // физика вернула тело к исходному виду (взорвалось в тесноте): поставить туда, где было
    if s.ready && c.distance(s.at) > 4.0 {
        let back = s.at + Vec3::Y * 0.6 - c;
        for i in 0..n {
            body.x[i] += back;
            body.x_last[i] += back;
            body.v[i] = Vec3::ZERO;
        }
        return;
    }
    let up = ay.normalize_or(Vec3::Y);
    let back = (az - up * az.dot(up)).normalize_or(Vec3::Z);
    s.turn = Quat::from_mat3(&we::bevy::math::Mat3::from_cols(up.cross(back), up, back));
    (s.at, s.up, s.ready) = (c, up, true);
    if dt <= 0.0 {
        return;
    }
    // приземление: мягкое тело тормозит не за кадр, поэтому помним самое быстрое падение
    s.was_down = s.was_down.min(vc.y);
    if vc.y > s.was_down * 0.45 {
        if s.was_down < -4.0 && s.grounded {
            s.landed = -s.was_down;
        }
        s.was_down = 0.0;
    }
    s.speed = vc;
    let still = vc.length() < 0.8 && s.airborne_s > 0.25;
    s.airborne_s = if s.grounded && !still { 0.0 } else { s.airborne_s + dt };

    let (fwd, right) = (Vec3::new(-view.yaw.sin(), 0.0, -view.yaw.cos()), Vec3::new(view.yaw.cos(), 0.0, -view.yaw.sin()));
    let want = if s.held { Vec3::ZERO } else { (right * input.movement.x + fwd * input.movement.y).clamp_length_max(1.0) };
    let going = want.length() > 0.1;
    let held = ui.held("jump") && !s.held;
    // в торте вязнет, в креме буксует
    // чем больше съел, тем тяжелее ползти
    let grip = (1.0 - 0.5 * s.goo) * (1.0 - 0.3 * s.mess * (1.0 - s.goo)) * (1.0 - 0.36 * (s.grown - 1.0));
    let half = HALF * s.grown;
    // узел, зажатый между посудой, может выстрелить: придержать
    for v in &mut body.v {
        *v = v.clamp_length_max(26.0);
        if s.goo > 0.0 {
            let k = (-2.4 * s.goo * dt).exp();
            *v = Vec3::new(v.x * k, if v.y > 0.0 { v.y * k } else { v.y }, v.z * k);
        }
    }
    let push = |body: &mut SoftBody, f: &dyn Fn(Vec3) -> Vec3| {
        for i in 0..n {
            body.v[i] += f((body.x[i] - c) / half);
        }
        body.wake();
    };
    // стоять макушкой вверх и лицом туда, куда ползёт (лица нет, но начинка поворачивается)
    let mut lean = up.cross(Vec3::Y) * if s.grounded { 60.0 } else { 40.0 };
    if up.y < -0.8 {
        lean += back * 20.0;
    }
    if going && up.y > 0.4 {
        let d = want.normalize();
        lean.y += 22.0 * (-back).cross(d).y.clamp(-1.0, 1.0) + if back.dot(d) > 0.9 { 14.0 } else { 0.0 };
    }
    let brake = if going || up.y < 0.9 || !s.grounded { 5.0 } else { 0.0 };
    let twist = (lean - spin * brake) * dt;
    if (going || up.y < 0.93) && !body.x.is_empty() {
        for i in 0..n {
            let r = body.x[i] - c;
            body.v[i] += twist.cross(r);
        }
        body.wake();
    }
    // ползёт шлепками: перед приподнимается и бросается вперёд, зад догоняет
    if s.grounded && going && s.charge == 0.0 {
        s.beat += dt * if input.run { 3.4 } else { 2.7 };
        if s.beat >= 1.0 {
            s.beat -= 1.0;
            s.crawled = true;
            let k = if input.run { 1.45 } else { 1.0 };
            let step = (c - s.beat_at).dot(want);
            s.jam = if step < 0.3 { (s.jam + 0.5).min(2.0) } else { 0.0 };
            s.beat_at = c;
            let hop = k * (1.0 + 0.5 * s.jam);
            let slow = (1.0 - vc.dot(want) / 3.6).clamp(0.15, 1.0);
            // и гасит занос вбок, чтобы поворачивать, а не скользить
            let side = Vec3::new(vc.x, 0.0, vc.z) - want * vc.dot(want).max(0.0) / want.length_squared();
            push(body, &|p| want * (2.9 * k * slow * grip) - side * 0.75 + Vec3::Y * hop * (1.0 - 0.2 * s.goo) * (2.2 + 1.2 * p.dot(want)));
        }
    } else if !going {
        (s.beat, s.jam) = (0.7, 0.0);
    }
    if !s.grounded && going && vc.xz().dot(want.xz()) < 3.2 {
        push(body, &|_| want * 7.0 * grip * dt);
    }
    // прыжок: держать, чтобы сжаться
    if held && s.grounded {
        s.charge = (s.charge + dt / 0.7).min(1.0);
        let k = 95.0 * s.charge * dt;
        push(body, &|p| Vec3::new(p.x * 0.25, -(p.y + 1.0) * 0.5, p.z * 0.25) * k);
    } else if s.charge > 0.0 {
        if s.grounded || s.airborne_s < 0.15 {
            let j = (4.5 + 4.5 * s.charge) * (1.0 - 0.45 * s.goo);
            push(body, &|p| Vec3::Y * (j * (1.0 + 0.12 * p.y) - vc.y.min(0.0)) + want * 3.0);
            s.jumped = true;
        }
        s.charge = 0.0;
    }
}

/// Доля между двумя шагами физики, с которой движок нарисовал тело: видна по самой подвижной из вершин.
fn drawn(slot: &SoftSlot, mesh: &Mesh, c: Vec3) -> f32 {
    let (Embedding::Lattice { idx, w }, Some(pos)) = (&slot.emb, mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3())) else { return 1.0 };
    let ends = |i: usize| (0..8).fold((Vec3::ZERO, Vec3::ZERO), |(a, b), k| (a + slot.body.x_last[idx[i][k] as usize] * w[i][k], b + slot.body.x[idx[i][k] as usize] * w[i][k]));
    let best = (0..pos.len()).step_by(97).map(|i| (i, ends(i))).max_by(|a, b| a.1.0.distance_squared(a.1.1).total_cmp(&b.1.0.distance_squared(b.1.1)));
    let Some((i, (from, to))) = best else { return 1.0 };
    let d = to - from;
    if d.length_squared() < 1e-8 { 1.0 } else { ((Vec3::from(pos[i]) + c - from).dot(d) / d.length_squared()).clamp(0.0, 1.0) }
}

fn carry(phys: Res<Physics>, meshes: Res<Assets<Mesh>>, time: Res<Time>, s: Res<State>, jelly: Query<(Entity, &Transform), (With<Jelly>, Without<Inside>)>, mut q: Query<(&mut Inside, &mut Transform)>) {
    let Some((e, me)) = jelly.iter().next() else { return };
    let Some(slot) = phys.soft.iter().flatten().find(|b| b.entity == e) else { return };
    let a = meshes.get(&slot.mesh).map_or(1.0, |m| drawn(slot, m, me.translation));
    for (mut i, mut t) in &mut q {
        i.pull = (i.pull + time.delta_secs() * 2.8).min(1.0);
        let k = i.pull * i.pull * (3.0 - 2.0 * i.pull);
        t.translation = i.from.lerp(point(&slot.body, i.at, a), k);
        t.rotation = t.rotation.slerp(s.turn * i.turn, k);
        if i.own {
            t.scale = Vec3::splat(s.grown);
        }
    }
}

/// Студень виден по толще: на просвет почти прозрачный, к краям густой и тёмный.
fn tint(phys: Res<Physics>, s: Res<State>, mut meshes: ResMut<Assets<Mesh>>, jelly: Query<(Entity, &Transform), With<Jelly>>, cam: Query<&Transform, With<WalkerCamera>>) {
    let (Some((e, me)), Some(eye)) = (jelly.iter().next(), cam.iter().next()) else { return };
    let Some(mut m) = phys.soft.iter().flatten().find(|b| b.entity == e).and_then(|b| meshes.get_mut(&b.mesh)) else { return };
    let eye = eye.translation - me.translation;
    let (Some(p), Some(n)) = (m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()), m.attribute(Mesh::ATTRIBUTE_NORMAL).and_then(|a| a.as_float3())) else { return };
    let c: Vec<[f32; 4]> = p.iter().zip(n).map(|(p, n)| {
        let rim = 1.0 - (eye - Vec3::from(*p)).normalize_or(Vec3::Y).dot(Vec3::from(*n)).clamp(0.0, 1.0);
        let k = rim * rim;
        let own = [0.72 - 0.2 * k, 0.33 - 0.12 * k, 0.045 - 0.02 * k, 0.25 + 0.62 * k];
        // крем пятнами, снизу гуще
        let spots = 0.5 + 0.5 * (p[0] * 9.0).sin() * (p[2] * 8.0 + 1.3).cos();
        let c = (s.mess * (1.7 - 0.9 * (p[1] / (HALF.y * s.grown)) - 0.5 * spots)).clamp(0.0, 1.0);
        let cream = [s.mess_colour[0], s.mess_colour[1], s.mess_colour[2], 0.97];
        std::array::from_fn(|i| own[i] + (cream[i] - own[i]) * c)
    }).collect();
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, c);
}

/// Идёт по настоящему времени: пока открыта панель, время игры стоит.
fn look(time: Res<Time<we::bevy::time::Real>>, input: Res<WalkInput>, s: Res<State>, rays: Rays, jelly: Query<Entity, With<Jelly>>, small: Query<(), With<Small>>, mut v: ResMut<View>, mut cam: Query<&mut Transform, (With<WalkerCamera>, Without<Walker>, Without<Mover>)>) {
    let Some(mut t) = cam.iter_mut().next() else { return };
    let dt = time.delta_secs().min(0.05);
    v.yaw -= input.look.x * 0.0026;
    v.pitch = (v.pitch - input.look.y * 0.0022).clamp(-1.35, 0.35);
    v.idle = if input.look.length_squared() > 0.0 { 0.0 } else { v.idle + dt };
    // на телефоне второй палец занят прыжком: камера сама заходит за спину
    if input.touch && v.idle > 0.8 {
        v.yaw -= input.movement.x * 0.9 * dt;
    }
    if v.show {
        v.yaw = std::f32::consts::PI - 0.7 + 0.15 * (time.elapsed_secs() * 0.35).sin();
        v.pitch = -0.2;
        v.back = 0.0;
    } else if v.back < 1.0 {
        // облетает его и встаёт за спину
        v.back = (v.back + dt / 1.6).min(1.0);
        let k = 1.0 - (-3.5 * dt).exp();
        v.yaw += (START_YAW - v.yaw) * k;
        v.pitch += (-0.42 - v.pitch) * k;
    }
    if s.ready {
        // на титуле герой справа от панели
        let aside = if v.show { Quat::from_rotation_y(v.yaw) * Vec3::new(-0.85, -0.2, 0.0) } else { Vec3::ZERO };
        let to = s.at + Vec3::Y * 0.45 * s.grown + aside;
        v.target = v.target.lerp(to, 1.0 - (-9.0 * dt).exp());
    }
    let turn = Quat::from_euler(EulerRot::YXZ, v.yaw, v.pitch, 0.0);
    let want = if v.show { 2.6 } else { 3.9 + 1.1 * s.grown };
    // пучок лучей к камере: иначе спинка стула закроет полгероя
    let (me, r) = (jelly.iter().next(), 0.4 * s.grown);
    let eye = v.target + turn * Vec3::Z * (want + 0.3);
    let free = [Vec3::ZERO, Vec3::X * r, Vec3::NEG_X * r, Vec3::Y * r * 0.6, Vec3::NEG_Y * r * 0.5]
        .into_iter()
        .filter_map(|o| {
            // посуда камере не помеха: луч идёт дальше сквозь неё
            let (mut from, dir) = (v.target + turn * o, (eye - v.target - turn * o).normalize());
            let mut left = want + 0.3;
            for _ in 0..5 {
                let h = rays.cast_except(me, from, dir, left)?;
                if !h.entity.is_some_and(|e| small.contains(e)) {
                    return Some(want + 0.3 - left + h.distance);
                }
                from = h.point + dir * 0.25;
                left -= h.distance + 0.25;
                if left <= 0.0 {
                    return None;
                }
            }
            None
        })
        .map(|d| (d - 0.3).max(1.3))
        .fold(want, f32::min);
    let k = if free < v.distance { 1.0 - (-25.0 * dt).exp() } else { 1.0 - (-3.0 * dt).exp() };
    v.distance += (free - v.distance) * k;
    // прижало к стене: смотреть чуть сверху, а не сквозь героя
    let above = Quat::from_euler(EulerRot::YXZ, v.yaw, (v.pitch - 0.7 * (1.0 - v.distance / want).max(0.0)).max(-1.4), 0.0);
    // если над ним не столешница: под столом камера остаётся низко
    let roof = rays.cast_except(me, v.target, above * Vec3::Z, v.distance + 0.3).is_some_and(|h| !h.entity.is_some_and(|e| small.contains(e)));
    let turn = if roof { turn } else { above };
    t.translation = v.target + turn * Vec3::Z * v.distance;
    t.rotation = turn;
    // в углу у стены: не за стену, а вверх вдоль неё
    let room = Vec3::new(crate::kitchen::ROOM[0], 0.0, crate::kitchen::ROOM[1]) - Vec3::new(0.35, 0.0, 0.35);
    if v.target.x.abs() < room.x && v.target.z.abs() < room.z {
        let inside = Vec3::new(t.translation.x.clamp(-room.x, room.x), t.translation.y, t.translation.z.clamp(-room.z, room.z));
        let lost = inside.distance(t.translation);
        if lost > 0.0 {
            t.translation = inside + Vec3::Y * lost * 1.4;
            t.look_at(v.target, Vec3::Y);
        }
    }
}
