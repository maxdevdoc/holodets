//! Новогодняя кухня: готовые модели (ASSETS.md) и простые невидимые тела под ними. Единица = 20 см.
use crate::dog::Lure;
use crate::jelly::{HALF, Inside, Jelly, Small, mould};
use crate::play::Food;
use we::bevy::render::render_resource::Face;
use we::prelude::*;

pub const TABLE: f32 = 3.75;
/// Стол: от и до по X, половина ширины.
pub const TABLE_X: [f32; 2] = [-10.0, 11.0];
pub const TABLE_Z: f32 = 2.5;
/// Половины комнаты (как в tools/models.py).
pub const ROOM: [f32; 2] = [16.0, 9.0];
/// Здесь его поставили.
pub const START: Vec3 = Vec3::new(-8.2, TABLE, 0.3);
/// Приоткрытая дверь: сюда и надо.
pub const EXIT: Vec3 = Vec3::new(16.5, 0.0, 4.2);

/// Салат и торт.
pub const GOO: [[f32; 2]; 2] = [[-3.9, -1.0], [4.3, 1.0]];

/// Холодильник; дверца на петле, поворот 0 = закрыта.
#[derive(Component)]
pub struct Fridge;
#[derive(Component)]
pub struct FridgeDoor;

/// Дверь в коридор: тугая, открывается наружу.
#[derive(Component)]
pub struct Door {
    pub open: f32,
}

impl Door {
    /// 0 = щель, 1 = настежь.
    pub fn at(open: f32) -> Transform {
        let turn = Quat::from_rotation_y(-0.1 - 1.3 * open);
        Transform { translation: Vec3::new(ROOM[0] + 0.1, 5.0, 6.75) + turn * Vec3::new(0.0, 0.0, -1.75), rotation: turn, ..default() }
    }
}

/// Стеклянная посуда: прозрачность рисует обычный материал Bevy.
#[derive(Component)]
struct Clear;

/// Огонёк свечи дрожит.
#[derive(Component)]
struct Flame(f32);

pub fn build(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (clear, flicker));
}

pub struct Kit<'a, 'w, 's> {
    pub c: Commands<'w, 's>,
    assets: &'a AssetServer,
}

impl Kit<'_, '_, '_> {
    /// Модель как есть: начало координат снизу посередине.
    pub fn show(&mut self, name: &str, at: Vec3, yaw: f32) -> Entity {
        let mesh = self.assets.load(format!("{name}.wecl"));
        self.c.spawn((ClusterMesh(mesh), ClusterMaterial::asset(), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)))).id()
    }
    /// Невидимое твёрдое тело. Мягкое тело сталкивается узлами решётки: тонкая ножка прошла бы между ними.
    fn solid(&mut self, at: [f32; 3], size: [f32; 3]) -> Entity {
        self.c.spawn((Transform::from_translation(at.into()), Visibility::default(), Body::fixed(), Shape::Box(Vec3::from(size) * 0.5))).id()
    }
    /// Модель, стоящая намертво: тело = ящик по её размеру.
    fn stand(&mut self, name: &str, at: Vec3, yaw: f32, size: [f32; 3]) -> Entity {
        self.show(name, at, yaw);
        let s = self.solid([at.x, at.y + size[1] * 0.5, at.z], size);
        self.c.entity(s).insert(Transform::from_xyz(at.x, at.y + size[1] * 0.5, at.z).with_rotation(Quat::from_rotation_y(yaw)));
        s
    }
    /// Плоская посуда: стоит, на неё можно вползти.
    fn plate(&mut self, name: &str, at: Vec3, yaw: f32, r: f32, h: f32) {
        self.show(name, at, yaw);
        self.c.spawn((Transform::from_translation(at + Vec3::Y * h * 0.5), Body::fixed(), Shape::Cylinder { radius: r, half_height: h * 0.5 }, PhysMaterial::GLASS, Small));
    }
    /// Подвижная вещь: тело вокруг середины, модель внутри. `lift` = насколько модель ниже середины тела.
    fn loose(&mut self, name: &str, at: Vec3, turn: Quat, shape: Shape, kg: f32, lift: f32) -> Entity {
        let model = if matches!(name, "flute" | "tumbler" | "decanter") {
            self.c.spawn((Prop::new(&format!("{name}.glb")), Clear, NotShadowCaster)).id()
        } else {
            self.show(name, Vec3::ZERO, 0.0)
        };
        self.c.entity(model).insert(Transform::from_xyz(0.0, -lift, 0.0));
        let e = self.c.spawn((Transform::from_translation(at + Vec3::Y * lift).with_rotation(turn), Visibility::default(), Body::rigid().mass(kg), shape, PhysMaterial::WOOD, Small)).id();
        self.c.entity(model).insert(ChildOf(e));
        e
    }
    fn light(&mut self, at: [f32; 3], lm: f32, range: f32, c: [f32; 3], shadow: bool) {
        self.c.spawn((PointLight { intensity: lm, range, color: Color::srgb(c[0], c[1], c[2]), shadow_maps_enabled: shadow, radius: 0.25, ..default() }, Transform::from_translation(at.into())));
    }
}

fn setup(commands: Commands, assets: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let mut k = Kit { c: commands, assets: &assets };
    let mut rng = Rng::new(2027);
    let (rx, rz) = (ROOM[0], ROOM[1]);

    // --- свет: две лампы над столом, окна, коридор
    // тени даёт один источник посередине: шесть граней карты теней на каждый, второй не окупается
    k.light([0.5, 10.2, 0.4], 1_700_000.0, 30.0, [1.0, 0.8, 0.56], true);
    for x in [-5.0, 6.0] {
        k.light([x, 8.6, 0.0], 420_000.0, 18.0, [1.0, 0.8, 0.56], false);
        let l = k.show("lamp", Vec3::new(x, 8.24, 0.0), 0.0);
        k.c.entity(l).insert(NotShadowCaster);
    }
    k.light([-3.0, 8.0, -7.6], 380_000.0, 16.0, [0.45, 0.6, 1.0], false);
    // внизу, где бегает пёс
    k.light([2.0, 6.4, 8.0], 620_000.0, 18.0, [1.0, 0.76, 0.52], false);

    // --- комната
    let room = k.show("room", Vec3::ZERO, 0.0);
    k.c.entity(room).insert(NotShadowCaster);
    let floor = k.show("floor", Vec3::ZERO, 0.0);
    k.c.entity(floor).insert(NotShadowCaster);
    for (at, size) in [
        ([2.0, -0.25, 0.0], [36.0, 0.5, 19.0]),
        ([0.0, 13.25, 0.0], [33.0, 0.5, 19.0]),
        ([-rx - 0.25, 6.5, 0.0], [0.5, 13.0, 19.0]),
        ([0.0, 6.5, rz + 0.25], [33.0, 13.0, 0.5]),
        ([0.0, 6.5, -rz - 0.25], [33.0, 13.0, 0.5]),
        ([rx + 0.25, 6.5, -3.0], [0.5, 13.0, 12.3]),
        ([rx + 0.25, 6.5, 8.0], [0.5, 13.0, 2.3]),
        ([rx + 0.25, 11.5, 5.0], [0.5, 3.0, 4.0]),
    ] {
        k.solid(at, size);
    }
    // за окнами ночь и снег
    let night = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(0.03, 0.055, 0.15), ..default() });
    let star = mats.add(StandardMaterial { base_color: Color::WHITE, emissive: LinearRgba::rgb(2.0, 2.2, 2.8), ..default() });
    let flake = meshes.add(Sphere::new(0.03).mesh().uv(8, 5));
    let pane = meshes.add(Cuboid::new(6.4, 7.4, 0.1));
    for x in [-8.0, 4.0] {
        k.c.spawn((Mesh3d(pane.clone()), MeshMaterial3d(night.clone()), Transform::from_xyz(x, 7.5, -rz - 1.2), NotShadowCaster));
        for _ in 0..60 {
            k.c.spawn((Mesh3d(flake.clone()), MeshMaterial3d(star.clone()), Transform::from_xyz(x + rng.range(-2.9, 2.9), rng.range(4.2, 10.9), -rz - rng.range(0.4, 1.0)), NotShadowCaster));
        }
    }
    // дверь и коридор: там светло и тепло
    let leaf = k.c.spawn((Door { open: 0.0 }, Body::kinematic(), Shape::Box(Vec3::new(0.12, 4.95, 1.75)), Door::at(0.0), Visibility::default())).id();
    let model = k.show("door", Vec3::new(0.0, -5.0, 1.75), 0.0);
    k.c.entity(model).insert(ChildOf(leaf));
    let glow = mats.add(StandardMaterial { base_color: Color::srgb(0.9, 0.66, 0.4), emissive: LinearRgba::rgb(1.2, 0.7, 0.3), perceptual_roughness: 1.0, ..default() });
    for (at, size) in [([rx + 3.4, 6.0, 5.0], [0.3f32, 13.0, 9.0]), ([rx + 1.8, 6.0, 0.9], [3.0, 13.0, 0.3]), ([rx + 1.8, 6.0, 9.3], [3.0, 13.0, 0.3]), ([rx + 1.8, 12.0, 5.0], [3.0, 0.3, 8.6])] {
        let s = k.solid(at, size);
        k.c.entity(s).insert((Mesh3d(meshes.add(Cuboid::new(size[0], size[1], size[2]))), MeshMaterial3d(glow.clone()), NotShadowCaster));
    }
    k.light([rx + 0.9, 5.0, 5.0], 650_000.0, 13.0, [1.0, 0.72, 0.42], false);

    // --- мебель
    let turn = std::f32::consts::FRAC_PI_2;
    k.stand("buffet", Vec3::new(-14.25, 0.0, 1.5), turn, [10.1, 11.0, 3.3]);
    k.stand("cabinet", Vec3::new(-2.0, 0.0, -7.1), 0.0, [5.0, 12.8, 3.6]);
    k.stand("stove", Vec3::new(8.9, 0.0, -7.3), 0.0, [2.5, 4.3, 3.2]);
    let fridge = k.show("fridge", Vec3::new(-15.35, 0.0, -6.3), turn);
    let leaf = k.show("fridgedoor", Vec3::new(2.06, 0.0, 2.85), 0.0);
    k.c.entity(leaf).insert((FridgeDoor, ChildOf(fridge)));
    k.c.entity(fridge).insert(Fridge);
    k.solid([-14.2, 4.3, -6.3], [3.5, 8.6, 4.3]);
    k.show("pot", Vec3::new(9.5, 4.3, -7.7), 0.7);
    k.show("clock", Vec3::new(8.9, 8.3, -rz + 0.17), 0.0);
    // 176 тысяч треугольников хвои в карте теней не окупаются
    let fir = k.show("fir", Vec3::new(12.9, 0.0, -5.6), 0.4);
    k.c.entity(fir).insert(NotShadowCaster);
    k.solid([12.9, 1.2, -5.6], [2.6, 2.4, 2.6]);

    // --- стол
    let mid = (TABLE_X[0] + TABLE_X[1]) * 0.5;
    let long = TABLE_X[1] - TABLE_X[0];
    k.show("table", Vec3::X * mid, 0.0);
    k.solid([mid, TABLE - 0.4, 0.0], [long, 0.8, 2.0 * TABLE_Z]);
    for x in [TABLE_X[0] + 0.7, mid, TABLE_X[1] - 0.7] {
        for z in [-1.95, 1.95] {
            k.solid([x, 1.5, z], [0.6, 3.0, 0.6]);
        }
    }
    // стулья: ступенька вниз и обратно
    for (x, z, yaw) in [(-7.0, 4.0, 0.06f32), (-2.2, 4.1, -0.05), (5.4, 4.0, 0.1), (-5.2, -4.0, 3.2), (1.0, -4.1, 3.08), (6.6, -4.0, 3.2)] {
        let root = k.c.spawn((Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(yaw)), Visibility::default())).id();
        // спинка у модели сзади, сиденьем к столу
        let model = k.show("chair", Vec3::ZERO, std::f32::consts::PI);
        for p in [model, k.solid([0.0, 1.2, -0.25], [2.1, 2.4, 2.1]), k.solid([0.0, 3.5, 1.05], [2.1, 2.7, 0.5])] {
            k.c.entity(p).insert(ChildOf(root));
        }
    }
    // подарки: по ним обратно на стол
    for (at, yaw, s) in [([3.45, 0.0, 4.2], 0.1f32, 1.0f32), ([1.9, 0.0, 4.5], 0.4, 0.7), ([10.4, 0.0, -4.2], 0.4, 1.0), ([14.4, 0.0, -2.2], 1.0, 0.8)] {
        let e = k.show("gift", at.into(), yaw);
        k.c.entity(e).insert(Transform::from_translation(at.into()).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(s)));
        let b = k.solid(at, [1.6 * s, 1.3 * s, 1.6 * s]);
        k.c.entity(b).insert(Transform::from_xyz(at[0], 0.65 * s, at[2]).with_rotation(Quat::from_rotation_y(yaw)));
    }

    let drop = meshes.add(Sphere::new(0.045).mesh().uv(12, 10));
    let fire = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(16.0, 7.5, 1.8), ..default() });
    table(&mut k, &mut rng, drop, fire);
    hero(&mut k, &mut meshes, &mut mats);
    crate::hostess::place(&mut k, &mut meshes, &mut mats);
}

fn table(k: &mut Kit, rng: &mut Rng, drop: Handle<Mesh>, fire: Handle<StandardMaterial>) {
    let y = TABLE;
    let on = |x: f32, z: f32| Vec3::new(x, y, z);
    // под ним самим блюдо
    k.plate("dish", on(START.x, START.z), 0.0, 1.0, 0.05);
    // то, что стоит: коридор из посуды, пройти можно, но виляя
    for (name, x, z, yaw, size) in [
        ("board", -6.9, -1.7, 0.2, [1.25f32, 0.16, 0.85]),
        ("cake", -0.9, 1.2, 0.0, [1.0, 0.36, 1.0]),
        ("carrotcake", -8.9, -1.7, 0.6, [0.95, 0.45, 0.95]),
        ("cucumbers", 1.9, 1.4, 1.4, [1.2, 0.1, 1.8]),
        ("teapot", 7.3, 1.7, 2.2, [0.8, 0.75, 1.0]),
    ] {
        let s = k.stand(name, on(x, z), yaw, size);
        k.c.entity(s).insert(Small);
    }
    for (x, z) in [(-7.0, 1.85), (-2.2, 1.85), (1.0, -1.8), (6.4, -1.8)] {
        k.plate("plate", on(x, z), x, 0.62, 0.05);
    }
    // сюда лучше не лезть
    for (name, at, r, top, colour, line) in [
        ("olivier", GOO[0], 1.3, 0.72, [0.9, 0.82, 0.55], "Оливье! Засасывает…"),
        ("torte", GOO[1], 1.15, 0.7, [0.95, 0.88, 0.8], "Торт. Вы вляпались по самую петрушку"),
    ] {
        let e = k.show(name, on(at[0], at[1]), 0.4);
        k.c.entity(e).insert(crate::goo::Goo { r, top, colour, line, flat: 0.0 });
        k.c.spawn((Transform::from_translation(on(at[0], at[1]) + Vec3::Y * 0.015), Body::fixed(), Shape::Cylinder { radius: r + 0.3, half_height: 0.015 }, PhysMaterial::GLASS, Small));
    }
    for (x, z, yaw) in [(8.6, 1.9, 0.4), (9.2, -1.8, 2.0)] {
        k.plate("saucer", on(x, z), 0.0, 0.35, 0.05);
        k.show("cup", on(x, z) + Vec3::Y * 0.05, yaw);
        let s = k.solid([x, y + 0.2, z], [0.42, 0.36, 0.42]);
        k.c.entity(s).insert(Small);
    }
    for (x, z) in [(-6.0, -2.1), (2.2, -2.05)] {
        let c = k.show("candles", on(x, z), 0.3);
        for (dx, h) in [(-0.53, 1.89), (0.0, 1.98), (0.53, 1.89)] {
            let f = k.c.spawn((Mesh3d(drop.clone()), MeshMaterial3d(fire.clone()), Flame(x + dx), Transform::from_xyz(dx, h, 0.0), NotShadowCaster)).id();
            k.c.entity(f).insert(ChildOf(c));
        }
        let s = k.solid([x, y + 0.9, z], [0.42, 1.8, 0.42]);
        k.c.entity(s).insert(Small);
        k.light([x, y + 2.3, z], 60_000.0, 6.0, [1.0, 0.55, 0.22], false);
    }
    // бокалы и бутылки: падают
    let round = |r: f32, h: f32| Shape::Cylinder { radius: r, half_height: h * 0.5 };
    for (x, z) in [(-6.2, 2.1), (-1.3, 2.1), (6.2, 2.15), (-4.0, -2.05), (0.1, -2.0), (5.7, -2.1), (2.6, -0.2)] {
        k.loose("flute", on(x, z) + Vec3::Y * 0.01, Quat::IDENTITY, round(0.17, 1.15), 5.0, 0.575);
    }
    for (x, z) in [(-3.4, 1.0), (4.4, 1.9), (10.3, -2.0)] {
        k.loose("tumbler", on(x, z) + Vec3::Y * 0.01, Quat::IDENTITY, round(0.21, 0.5), 5.0, 0.25);
    }
    k.loose("champagne", on(-0.6, -1.4) + Vec3::Y * 0.01, Quat::IDENTITY, round(0.2, 1.58), 30.0, 0.79);
    k.loose("wine", on(7.9, -1.9) + Vec3::Y * 0.01, Quat::IDENTITY, round(0.19, 1.49), 30.0, 0.745);
    k.loose("salt", on(-6.6, -1.7) + Vec3::Y * 0.01, Quat::from_rotation_y(0.4), Shape::Box(Vec3::new(0.1, 0.255, 0.08)), 4.0, 0.255);

    // --- колбаса для пса: в холодец не лезет, зато сталкивается
    for (at, yaw) in [(on(-3.6, 2.2), 0.1f32), (on(6.3, 2.2), 0.1), (on(9.6, 1.7), 0.35)] {
        let e = k.loose("salami", at + Vec3::Y * 0.02, Quat::from_rotation_y(yaw), Shape::Box(Vec3::new(0.52, 0.17, 0.17)), 7.0, 0.19);
        k.c.entity(e).insert(Lure::default());
    }

    // --- съедобное и не очень
    let food = |k: &mut Kit, name: &'static str, model: &str, at: Vec3, turn: Quat, shape: Shape, kg: f32, size: f32| {
        let e = k.loose(model, at, turn, shape, kg, 0.0);
        k.c.entity(e).insert(Food { name, size, kg });
    };
    let dry = |x: f32, z: f32| GOO.iter().all(|g| Vec2::new(x, z).distance(Vec2::from(*g)) > 1.6);
    // кубики салата: россыпью вдоль стола, последние десять на полу
    for i in 0..44 {
        let p = if i < 34 { on(rng.range(-6.8, 10.4), rng.range(-2.2, 2.2)) + Vec3::Y * 0.7 } else { Vec3::new(rng.range(-9.0, 14.0), 0.3, rng.range(5.6, 7.6)) };
        if i < 34 && !dry(p.x, p.z) {
            continue;
        }
        food(k, "морковка", "carrot", p, Quat::from_rotation_y(rng.f() * 3.0), Shape::Box(Vec3::splat(0.085)), 2.0, 0.1);
    }
    for _ in 0..20 {
        let p = on(rng.range(-6.5, 10.3), rng.range(-2.1, 2.1)) + Vec3::Y * 0.8;
        if !dry(p.x, p.z) {
            continue;
        }
        food(k, "огурец", "slice", p, Quat::from_rotation_z(1.57), Shape::Cylinder { radius: 0.095, half_height: 0.02 }.lying(), 1.5, 0.1);
    }
    for (x, z) in [(-6.1, 0.4), (-6.0, -0.9), (0.7, 0.2), (2.4, 0.4), (6.0, -0.7), (8.6, 0.9), (9.3, -0.4), (10.2, 0.6)] {
        food(k, "мандарин", "mandarin", on(x, z) + Vec3::Y * 0.2, Quat::from_rotation_y(x * 3.0), Shape::Ball(0.175), 8.0, 0.19);
    }
    for (x, z) in [(-7.8, 5.9), (0.2, 6.2), (8.4, 4.6), (12.9, 1.4)] {
        food(k, "мандарин", "mandarin", Vec3::new(x, 0.2, z), Quat::from_rotation_y(x), Shape::Ball(0.175), 8.0, 0.19);
    }
    for (x, z) in [(-1.9, -0.9), (6.2, 0.5)] {
        food(k, "лимон", "lemon", on(x, z) + Vec3::Y * 0.22, Quat::from_rotation_z(1.5), Shape::Ball(0.18), 9.0, 0.21);
    }
    food(k, "гранат", "pomegranate", on(8.6, -0.8) + Vec3::Y * 0.3, Quat::IDENTITY, Shape::Ball(0.28), 14.0, 0.3);
    food(k, "луковица", "onion", on(1.4, -0.7) + Vec3::Y * 0.2, Quat::IDENTITY, Shape::Ball(0.175), 7.0, 0.2);
    for (x, z) in [(-2.2, 1.85), (6.4, -1.8)] {
        food(k, "круассан", "croissant", on(x, z) + Vec3::Y * 0.3, Quat::from_rotation_y(0.7), Shape::Box(Vec3::new(0.42, 0.13, 0.17)), 6.0, 0.32);
    }
    food(k, "огурец целиком", "cucumber", on(-1.5, -2.1) + Vec3::Y * 0.2, Quat::from_rotation_y(0.4), Shape::Box(Vec3::new(0.1, 0.11, 0.36)), 6.0, 0.28);
    for (name, model, x, z, r, h) in [("шпроты", "fish", 9.9, -1.2, 0.18, 0.16), ("сгущёнка", "milk", 0.5, 2.0, 0.13, 0.26)] {
        let e = k.loose(model, on(x, z) + Vec3::Y * 0.01, Quat::from_rotation_y(2.0), round(r, h), 8.0, h * 0.5);
        k.c.entity(e).insert(Food { name, size: 0.2, kg: 8.0 });
    }
    for (x, z, yaw) in [(-7.9, 1.75, 0.05f32), (-3.1, 1.75, 0.0), (1.9, -1.8, 0.1)] {
        food(k, "вилка", "fork", on(x, z) + Vec3::Y * 0.1, Quat::from_rotation_y(yaw), Shape::Box(Vec3::new(0.08, 0.03, 0.5)), 10.0, 0.3);
    }
    food(k, "дедушкины очки", "glasses", on(-0.6, 0.1) + Vec3::Y * 0.2, Quat::from_rotation_y(0.6), Shape::Box(Vec3::new(0.36, 0.09, 0.3)), 5.0, 0.32);
    food(k, "пульт от телевизора", "remote", Vec3::new(9.8, 0.2, 3.6), Quat::from_rotation_y(0.7), Shape::Box(Vec3::new(0.15, 0.06, 0.48)), 12.0, 0.4);
}

fn hero(k: &mut Kit, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let aspic = mats.add(StandardMaterial {
        // цвет и густота в вершинах: jelly::tint
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(0.035, 0.014, 0.003),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.08,
        reflectance: 0.8,
        cull_mode: Some(Face::Back),
        ..default()
    });
    let at = START + Vec3::Y * (0.13 + HALF.y);
    k.c.spawn((Jelly, Mesh3d(meshes.add(mould(HALF))), MeshMaterial3d(aspic), Transform::from_translation(at), Body::soft().cells(4), PhysMaterial { density: 700.0, friction: 0.55, stiffness: 0.33, damping: 0.8, ..PhysMaterial::JELLY }));
    // начинка: мясо, морковь, зелень. Лица нет: это холодец
    let mut rng = Rng::new(5);
    let part = |k: &mut Kit, name: &str, p: [f32; 3], turn: Quat| {
        let e = k.show(name, at, 0.0);
        k.c.entity(e).insert(Inside { at: p.into(), turn, pull: 1.0, from: at, own: true });
    };
    for i in 0..15 {
        let a = i as f32 * 2.4;
        let r = 0.72 * ((i as f32 + 0.5) / 15.0).sqrt();
        let p = [r * a.cos(), rng.range(-0.75, 0.35), r * a.sin()];
        let flat = Quat::from_euler(EulerRot::YXZ, rng.f() * 6.0, rng.range(-0.4, 0.4), rng.range(-0.4, 0.4));
        match i % 5 {
            0 | 1 | 3 => part(k, "meat", p, flat),
            2 => part(k, "ring", [p[0], 0.45, p[2]], flat),
            _ => part(k, "slice", p, flat * Quat::from_rotation_z(1.4)),
        }
    }
    part(k, "parsley", [0.0, 0.93, 0.0], Quat::IDENTITY);
}

/// Лежачий цилиндр: ось модели огурца по X, у физики цилиндр по Y.
trait Lying {
    fn lying(self) -> Shape;
}

impl Lying for Shape {
    fn lying(self) -> Shape {
        match self {
            Shape::Cylinder { radius, half_height } => Shape::Box(Vec3::new(half_height, radius, radius)),
            s => s,
        }
    }
}

/// Модель бокала загрузилась: заменить её материал стеклом.
fn clear(mut commands: Commands, new: Query<Entity, Added<MeshMaterial3d<StandardMaterial>>>, up: Query<&ChildOf>, glass: Query<(), With<Clear>>, mut mats: ResMut<Assets<StandardMaterial>>, mut look: Local<Option<Handle<StandardMaterial>>>) {
    for e in &new {
        if up.iter_ancestors(e).any(|a| glass.contains(a)) {
            let m = look.get_or_insert_with(|| {
                mats.add(StandardMaterial { base_color: Color::srgba(0.85, 0.93, 1.0, 0.16), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.04, reflectance: 0.9, ..default() })
            });
            commands.entity(e).insert((MeshMaterial3d(m.clone()), NotShadowCaster));
        }
    }
}

fn flicker(time: Res<Time>, mut q: Query<(&Flame, &mut Transform)>) {
    for (f, mut t) in &mut q {
        let k = time.elapsed_secs() * 9.0 + f.0 * 7.0;
        t.scale = Vec3::new(0.85, 1.9 + 0.22 * k.sin() + 0.14 * (k * 2.3).sin(), 0.85);
    }
}
