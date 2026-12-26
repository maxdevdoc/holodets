//! Щенок под столом. Пока холодец наверху, она бегает следом по полу; упал: догонит и откусит.
use crate::jelly::{Jelly, State, grow};
use crate::kitchen::{ROOM, TABLE};
use crate::play::{Game, sfx, weight};
use we::advanced::Physics;
use we::prelude::*;

/// Дорожка вдоль стола и дорожка перед дверью: там не мешают стулья.
const LANE_Z: f32 = 6.4;
const LANE_X: f32 = ROOM[0] - 2.6;
/// Рост модели 2.4 единицы, щенок 43 см.
const SCALE: f32 = 0.9;
/// Нос впереди середины.
const NOSE: f32 = 1.65;

/// Колбаса: упала на пол, и псу не до холодца.
#[derive(Component, Default)]
pub struct Lure {
    /// Сколько её уже едят, с.
    pub eaten: f32,
}

#[derive(Component, Default)]
pub struct Dog {
    /// Жуёт: ещё столько секунд.
    chew: f32,
    /// Кусает: время от начала рывка.
    snap: Option<f32>,
    /// Упёрлась: время и куда обходит.
    stuck: f32,
    dodge: f32,
    side: f32,
    bark: f32,
    /// Холодец упал, а пёс не верит своему счастью: ещё столько секунд смотрит.
    awe: f32,
    pub told: bool,
    /// Прямая дорога к холодцу и к упавшей колбасе свободна.
    sees: bool,
    smells: bool,
    /// Для автопилота.
    pub busy: bool,
}

pub fn build(app: &mut App) {
    app.add_systems(Startup, |mut commands: Commands| {
        commands.spawn((
            Dog::default(),
            Character::new("dog.glb").clips("Idle_1", "Walk", "Run", "Jump").speeds(1.8, 6.0).scaled(SCALE),
            Mover { height: 1.6, turn_speed: 7.0, ..Mover::new(0.6) },
            Transform::from_xyz(-16.0, 0.0, LANE_Z).with_rotation(Quat::from_rotation_y(1.2)),
        ));
    })
    .add_systems(we::bevy::app::PostUpdate, watch.before(we::bevy::transform::TransformSystems::Propagate).run_if(|c: Res<RunConfig>| c.get("watch").is_some()))
    .add_systems(Update, (look, hunt).chain().after(crate::play::absorb));
}

/// `?watch=1`: камера у пса, для проверки и видео.
fn watch(dog: Query<&Transform, With<Dog>>, mut cam: Query<&mut Transform, (With<WalkerCamera>, Without<Dog>)>, mut from: Local<Vec3>) {
    let (Some(d), Some(mut c)) = (dog.iter().next(), cam.iter_mut().next()) else { return };
    let want = d.translation + Vec3::new(2.4, 2.4, 2.0);
    *from = if from.distance(want) > 8.0 { want } else { from.lerp(want, 0.06) };
    *c = Transform::from_translation(*from).looking_at(d.translation + Vec3::Y * 0.8, Vec3::Y);
}

/// Лучи отдельно: они читают физику и всех ходящих, а охота их меняет.
fn look(rays: Rays, s: Res<State>, jelly: Query<Entity, With<Jelly>>, lures: Query<(Entity, &Transform), With<Lure>>, mut q: Query<(&mut Dog, &Transform)>) {
    let (Some((mut d, t)), Some(prey)) = (q.iter_mut().next(), jelly.iter().next()) else { return };
    let at = t.translation;
    d.sees = clear_way(&rays, prey, at, s.at);
    let near = lures.iter().filter(|(_, l)| l.translation.y < 1.0).min_by(|a, b| a.1.translation.distance(at).total_cmp(&b.1.translation.distance(at)));
    d.smells = near.is_some_and(|(e, l)| clear_way(&rays, e, at, l.translation));
}

/// Куда бежать, чтобы попасть в `to`, не упираясь в стулья: по дорожкам, угол между ними у двери.
fn route(from: Vec2, to: Vec2) -> Vec2 {
    let on_x = |p: Vec2| (p.x - LANE_X).abs() < 1.2;
    let on_z = |p: Vec2| (p.y - LANE_Z).abs() < 1.0;
    let corner = Vec2::new(LANE_X, LANE_Z);
    if (on_x(from) && on_x(to)) || (on_z(from) && on_z(to)) {
        to
    } else if on_x(from) || on_z(from) {
        corner
    } else if from.x > ROOM[0] - 4.6 {
        Vec2::new(LANE_X, from.y)
    } else {
        Vec2::new(from.x, LANE_Z)
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn hunt(
    mut commands: Commands,
    time: Res<Time>,
    mut s: ResMut<State>,
    h: Res<crate::hostess::Hostess>,
    mut game: ResMut<Game>,
    mut phys: ResMut<Physics>,
    mut ui: ResMut<Ui>,
    jelly: Query<Entity, With<Jelly>>,
    mut lures: Query<(Entity, &mut Lure, &Transform), Without<Dog>>,
    inside: Query<(Entity, &crate::jelly::Inside)>,
    mut q: Query<(&mut Dog, &mut Mover, &mut Character, &Transform), Without<Walker>>,
) {
    let (dt, Some((mut d, mut m, mut c, t)), Some(prey)) = (time.delta_secs().min(0.05), q.iter_mut().next(), jelly.iter().next()) else { return };
    if dt <= 0.0 || !s.ready {
        return;
    }
    let at = t.translation;
    let here = at.xz();
    let nose = here + (t.rotation * Vec3::NEG_Z).xz() * NOSE;
    d.bark -= dt;
    d.busy = false;
    // при хозяйке пёс хороший
    if game.over || h.looking() {
        m.velocity = Vec2::ZERO;
        return;
    }

    // колбаса на полу важнее всего
    let fallen = lures.iter_mut().filter(|(_, _, t)| t.translation.y < 1.0).min_by(|a, b| a.2.translation.distance(at).total_cmp(&b.2.translation.distance(at)));
    if let (Some((e, mut lure, lt)), None) = (fallen, d.snap) {
        d.busy = true;
        if !d.told {
            d.told = true;
            ui.toast("Колбаса упала. Псу теперь не до вас!", 2.6);
        }
        let p = lt.translation.xz();
        if nose.distance(p) < 0.75 || here.distance(p) < NOSE + 0.4 {
            m.velocity = (p - here).normalize_or_zero() * 0.12;
            if c.action.as_deref() != Some("Eating") {
                c.play("Eating");
                sfx(&mut commands, &game, "bite.wav", 0.25, 0.8);
            }
            lure.eaten += dt;
            if lure.eaten > 6.0 {
                commands.entity(e).despawn();
                c.stop();
            }
        } else {
            if c.action.is_some() {
                c.stop();
            }
            let free = d.smells;
            go(&mut d, &mut m, here, p, 5.4, dt, free);
        }
        return;
    }
    if d.chew > 0.0 {
        d.chew -= dt;
        d.busy = true;
        // уносит кусок в сторону, чтобы не загораживать подъём, и ест там
        let den = Vec2::new(here.x.clamp(-22.0, 24.0), LANE_Z + 0.6);
        if d.chew > 4.6 && here.distance(den) > 0.5 {
            m.velocity = (den - here).normalize_or_zero() * 4.0;
        } else {
            m.velocity = Vec2::ZERO;
            if c.action.is_none() {
                c.play("Eating");
            }
        }
        if d.chew <= 0.0 {
            c.stop();
        }
        return;
    }

    let prey_at = s.at.xz();
    let low = s.at.y < 1.6 && s.at.x < ROOM[0];
    if s.at.y > TABLE {
        d.awe = 2.2;
    }
    // рывок и укус
    if let Some(k) = &mut d.snap {
        *k += dt;
        let reach = nose.distance(prey_at) < 0.75 + 0.62 * s.grown;
        m.velocity = (prey_at - here).normalize_or_zero() * 2.5;
        if *k > 0.32 {
            d.snap = None;
            if reach && s.at.y < 2.3 {
                bite(&mut commands, &mut s, &mut game, &mut phys, &mut ui, prey, at, &inside);
                // наелся: есть время уползти
                d.chew = 6.5;
            } else {
                d.chew = 0.5;
            }
        }
        return;
    }
    if low && game.on && d.awe > 0.0 {
        d.awe -= dt;
        m.velocity = (prey_at - here).normalize_or_zero() * 0.12;
        seat(&mut c, false);
    } else if low && game.on {
        seat(&mut c, false);
        if nose.distance(prey_at) < 0.55 + 0.62 * s.grown {
            d.snap = Some(0.0);
            sfx(&mut commands, &game, "bark.wav", 0.3, 1.15);
            return;
        }
        let free = d.sees || here.distance(prey_at) < 2.4;
        go(&mut d, &mut m, here, prey_at, 3.9, dt, free);
    } else {
        // холодец наверху: держаться рядом и смотреть голодными глазами
        let to = if s.at.x > ROOM[0] - 6.0 { Vec2::new(LANE_X, s.at.z.clamp(-2.0, 5.5)) } else { Vec2::new(s.at.x.clamp(-23.5, 24.0) + 0.8, LANE_Z) };
        // сел: встаёт, только когда холодец отполз подальше
        let sits = c.action.as_deref() == Some("Sit");
        if here.distance(to) > if sits { 2.6 } else { 1.1 } {
            seat(&mut c, false);
            let far = here.distance(to);
            go(&mut d, &mut m, here, to, if far > 3.0 { 5.0 } else { 2.2 }, dt, false);
        } else {
            m.velocity = (prey_at - here).normalize_or_zero() * 0.12;
            (d.stuck, d.dodge) = (0.0, 0.0);
            seat(&mut c, m.speed < 0.3);
        }
    }
    if d.bark <= 0.0 && game.on {
        d.bark = if low { 2.6 } else { 5.0 + 3.0 * (time.elapsed_secs() * 1.7).sin().abs() };
        let near = 1.0 - (at.distance(s.at) / 16.0).min(0.8);
        sfx(&mut commands, &game, "bark.wav", 0.22 * near, 1.05 + 0.08 * (time.elapsed_secs() * 3.1).sin());
    }
}

fn seat(c: &mut Character, on: bool) {
    let sits = c.action.as_deref() == Some("Sit");
    if on && !sits {
        c.play("Sit");
    } else if !on && sits {
        c.stop();
    }
}

/// Нет ли между псом и целью стула или ножки.
fn clear_way(rays: &Rays, skip: Entity, from: Vec3, to: Vec3) -> bool {
    let (a, b) = (from.with_y(0.9), to.with_y(0.9));
    let d = b - a;
    let l = d.length();
    l < 0.1 || rays.cast_except(Some(skip), a + d / l * 0.8, d / l, (l - 1.6).max(0.05)).is_none()
}

fn go(d: &mut Dog, m: &mut Mover, here: Vec2, to: Vec2, speed: f32, dt: f32, straight: bool) {
    let to = if straight { to } else { route(here, to) };
    let mut dir = (to - here).normalize_or_zero();
    // уткнулась: шаг вбок, в другой раз в другую сторону
    d.stuck = if m.speed < 0.25 * speed { d.stuck + dt } else { 0.0 };
    if d.stuck > 0.6 {
        (d.stuck, d.dodge) = (0.0, 0.7);
        d.side = if d.side > 0.0 { -1.0 } else { 1.0 };
    }
    if d.dodge > 0.0 {
        d.dodge -= dt;
        dir = (dir * 0.2 + Vec2::new(-dir.y, dir.x) * d.side).normalize_or_zero();
    }
    m.velocity = dir * speed;
}

#[allow(clippy::too_many_arguments)]
fn bite(commands: &mut Commands, s: &mut State, game: &mut Game, phys: &mut Physics, ui: &mut Ui, prey: Entity, dog: Vec3, inside: &Query<(Entity, &crate::jelly::Inside)>) {
    let Some(body) = phys.soft.iter_mut().flatten().find(|b| b.entity == prey).map(|b| &mut b.body) else { return };
    let by = 0.94f32;
    grow(body, by, Vec3::ZERO, 0.0);
    s.grown *= by;
    let away = (body.centroid() - dog).with_y(0.0).normalize_or(Vec3::X) * 5.0 + Vec3::Y * 4.0;
    body.v.iter_mut().for_each(|v| *v += away);
    body.wake();
    // последнее съеденное достаётся псу
    if let Some((e, _)) = inside.iter().filter(|(_, i)| !i.own).last() {
        commands.entity(e).despawn();
        game.count = game.count.saturating_sub(1);
    }
    game.kg -= 0.4;
    game.bites += 1;
    sfx(commands, game, "bite.wav", 0.4, 1.0);
    if weight(game) < 0.75 {
        game.eaten_up = true;
    } else {
        ui.toast(["Ам! Пёс откусил кусок. Скорее на стол!", "Ам! Вас стало меньше.", "Ам! Пёс доволен. Вы нет."][(game.bites as usize - 1) % 3], 2.4);
    }
}
