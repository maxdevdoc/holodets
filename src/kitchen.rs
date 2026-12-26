//! Новогодняя кухня из простых форм. Стол 1.6 x 1 м, высота 75 см; единица = 20 см.
use crate::jelly::{HALF, Inside, Jelly, mould};
use crate::play::Food;
use we::bevy::asset::RenderAssetUsages;
use we::bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use we::bevy::mesh::{Indices, PrimitiveTopology};
use we::bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};
use we::prelude::*;

pub const TABLE: f32 = 3.75;
/// Приоткрытая дверь: сюда и надо.
pub const EXIT: Vec3 = Vec3::new(10.6, 0.0, 4.2);

/// Дверь в коридор: тугая, открывается наружу.
#[derive(Component)]
pub struct Door {
    pub open: f32,
}

impl Door {
    /// 0 = щель, 1 = настежь.
    pub fn at(open: f32) -> Transform {
        let turn = Quat::from_rotation_y(-0.1 - 1.3 * open);
        Transform { translation: Vec3::new(10.1, 5.0, 6.75) + turn * Vec3::new(0.0, 0.0, -1.7), rotation: turn, ..default() }
    }
}

#[derive(Component)]
pub struct Garland(f32);

pub fn build(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, twinkle);
}

struct Kit<'a, 'w, 's> {
    c: Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    mats: &'a mut Assets<StandardMaterial>,
}

impl Kit<'_, '_, '_> {
    fn mat(&mut self, r: f32, g: f32, b: f32, rough: f32) -> Handle<StandardMaterial> {
        self.mats.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: rough, ..default() })
    }
    /// Неподвижный ящик: середина, размер.
    fn block(&mut self, at: [f32; 3], size: [f32; 3], m: &Handle<StandardMaterial>) -> Entity {
        self.c.spawn((Mesh3d(self.meshes.add(tiled_box(size.into()))), MeshMaterial3d(m.clone()), Transform::from_translation(at.into()), Body::fixed(), Shape::Box(Vec3::from(size) * 0.5))).id()
    }
    /// Невидимое твёрдое тело. Мягкое тело сталкивается узлами решётки: тонкая ножка прошла бы между ними.
    fn solid(&mut self, at: [f32; 3], size: [f32; 3]) -> Entity {
        self.c.spawn((Transform::from_translation(at.into()), Visibility::default(), Body::fixed(), Shape::Box(Vec3::from(size) * 0.5))).id()
    }
    fn deco(&mut self, mesh: Mesh, m: &Handle<StandardMaterial>, t: Transform) -> Entity {
        self.c.spawn((Mesh3d(self.meshes.add(mesh)), MeshMaterial3d(m.clone()), t)).id()
    }
    /// Тело вращения, твёрдое и подвижное.
    fn dish(&mut self, profile: &[[f32; 2]], m: &Handle<StandardMaterial>, at: Vec3, kg: f32, fixed: bool) -> Entity {
        let body = if fixed { Body::fixed() } else { Body::rigid().mass(kg) };
        self.c.spawn((Mesh3d(self.meshes.add(lathe(profile))), MeshMaterial3d(m.clone()), Transform::from_translation(at), body, PhysMaterial::GLASS)).id()
    }
}

/// Коробка с развёрткой в единицах мира: узоры не растягиваются.
fn tiled_box(size: Vec3) -> Mesh {
    let mut m = Mesh::from(Cuboid::from_size(size));
    let p: Vec<[f32; 3]> = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
    let n: Vec<[f32; 3]> = m.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap().to_vec();
    let uv: Vec<[f32; 2]> = p.iter().zip(&n).map(|(p, n)| if n[1].abs() > 0.5 { [p[0], p[2]] } else if n[0].abs() > 0.5 { [p[2], p[1]] } else { [p[0], p[1]] }).collect();
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m
}

/// Точки (радиус, высота) снизу вверх, вокруг оси Y.
fn lathe(profile: &[[f32; 2]]) -> Mesh {
    let seg = 40u32;
    let (mut pos, mut idx) = (vec![], vec![]);
    for [r, y] in profile {
        for s in 0..=seg {
            let a = std::f32::consts::TAU * s as f32 / seg as f32;
            pos.push([r * a.cos(), *y, r * a.sin()]);
        }
    }
    for k in 0..profile.len() as u32 - 1 {
        for s in 0..seg {
            let (a, b) = (k * (seg + 1) + s, (k + 1) * (seg + 1) + s);
            idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let uv = vec![[0.0f32; 2]; pos.len()];
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_indices(Indices::U32(idx));
    m.compute_smooth_normals();
    m
}

fn pattern(images: &mut Assets<Image>, f: impl Fn(f32, f32) -> [f32; 3]) -> Handle<Image> {
    let n = 256u32;
    let data = (0..n * n).flat_map(|i| { let c = f((i % n) as f32 / n as f32, (i / n) as f32 / n as f32); [c[0], c[1], c[2], 1.0].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8) }).collect();
    let mut img = Image::new(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
    images.add(img)
}

fn setup(commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let mut k = Kit { c: commands, meshes: &mut meshes, mats: &mut mats };
    let mut rng = Rng::new(2027);

    // --- свет: лампа над столом, окно, тёплая гирлянда
    k.c.spawn((PointLight { intensity: 1_900_000.0, range: 26.0, color: Color::srgb(1.0, 0.82, 0.6), shadow_maps_enabled: true, radius: 0.3, ..default() }, Transform::from_xyz(0.0, 9.6, 0.0)));
    k.c.spawn((PointLight { intensity: 500_000.0, range: 22.0, color: Color::srgb(0.5, 0.65, 1.0), ..default() }, Transform::from_xyz(-2.0, 8.0, -7.5)));
    k.c.spawn((PointLight { intensity: 420_000.0, range: 14.0, color: Color::srgb(1.0, 0.6, 0.35), ..default() }, Transform::from_xyz(7.0, 4.0, 6.5)));

    // --- комната
    let tiles = pattern(&mut images, |u, v| {
        let (a, b) = ((u * 2.0) as i32, (v * 2.0) as i32);
        let edge = [u, v].iter().any(|x| (x * 2.0).fract() < 0.02);
        if edge { [0.35, 0.3, 0.27] } else if (a + b) % 2 == 0 { [0.86, 0.8, 0.7] } else { [0.56, 0.33, 0.24] }
    });
    let floor = k.mats.add(StandardMaterial { base_color_texture: Some(tiles), perceptual_roughness: 0.35, uv_transform: we::bevy::math::Affine2::from_scale(Vec2::splat(0.33)), ..default() });
    let paper = pattern(&mut images, |u, v| {
        let d = ((u - 0.5) * 2.0).abs() + ((v - 0.5) * 2.0).abs();
        if (d - 0.8).abs() < 0.05 || d < 0.16 { [0.8, 0.62, 0.38] } else { [0.45, 0.56, 0.5] }
    });
    let wall = k.mats.add(StandardMaterial { base_color_texture: Some(paper), perceptual_roughness: 0.95, ..default() });
    let white = k.mat(0.9, 0.88, 0.84, 0.6);
    let wood = k.mat(0.42, 0.25, 0.14, 0.55);
    let pale = k.mat(0.72, 0.52, 0.32, 0.6);
    let dark = k.mat(0.09, 0.09, 0.1, 0.4);
    k.block([0.0, -0.25, 0.0], [20.0, 0.5, 17.0], &floor);
    k.block([0.0, 13.2, 0.0], [20.0, 0.4, 17.0], &white);
    k.block([-10.2, 6.5, 0.0], [0.4, 13.0, 17.0], &wall);
    k.block([0.0, 6.5, 8.7], [20.0, 13.0, 0.4], &wall);
    // дальняя стена с окном
    k.block([-7.0, 6.5, -8.7], [6.0, 13.0, 0.4], &wall);
    k.block([6.0, 6.5, -8.7], [8.0, 13.0, 0.4], &wall);
    k.block([-1.0, 2.2, -8.7], [6.0, 4.4, 0.4], &wall);
    k.block([-1.0, 12.0, -8.7], [6.0, 2.0, 0.4], &wall);
    k.block([-1.0, 4.45, -8.2], [6.6, 0.2, 1.3], &white);
    for x in [-3.9, -1.0, 1.9] {
        k.block([x, 7.8, -8.7], [0.25, 6.6, 0.3], &white);
    }
    let night = k.mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(0.035, 0.06, 0.16), ..default() });
    k.deco(Mesh::from(Cuboid::new(6.0, 6.8, 0.1)), &night, Transform::from_xyz(-1.0, 7.7, -9.4));
    let star = k.mats.add(StandardMaterial { base_color: Color::WHITE, emissive: LinearRgba::rgb(2.2, 2.4, 3.0), ..default() });
    let flake = k.meshes.add(Sphere::new(0.035).mesh().uv(8, 5));
    for _ in 0..70 {
        k.c.spawn((Mesh3d(flake.clone()), MeshMaterial3d(star.clone()), Transform::from_xyz(rng.range(-3.8, 1.8), rng.range(4.6, 10.9), rng.range(-9.3, -8.95)), NotShadowCaster));
    }
    // стена с приоткрытой дверью
    k.block([10.2, 6.5, -2.6], [0.4, 13.0, 11.8], &wall);
    k.block([10.2, 6.5, 7.7], [0.4, 13.0, 1.8], &wall);
    k.block([10.2, 11.5, 5.0], [0.4, 3.0, 3.6], &wall);
    let leaf = k.block([0.0, 5.0, 0.0], [0.2, 9.9, 3.4], &white);
    k.c.entity(leaf).insert((Door { open: 0.0 }, Body::kinematic(), Door::at(0.0)));
    // коридор: там светло и тепло
    let glow = k.mats.add(StandardMaterial { base_color: Color::srgb(0.9, 0.66, 0.4), emissive: LinearRgba::rgb(1.5, 0.85, 0.36), perceptual_roughness: 1.0, ..default() });
    k.block([13.2, 6.0, 5.0], [0.3, 13.0, 9.0], &glow);
    k.block([11.7, 6.0, 0.9], [3.0, 13.0, 0.3], &glow);
    k.block([11.7, 6.0, 9.3], [3.0, 13.0, 0.3], &glow);
    k.block([11.7, 12.0, 5.0], [3.0, 0.3, 8.6], &white);
    k.block([11.7, -0.25, 5.0], [3.4, 0.5, 9.0], &floor);
    k.c.spawn((PointLight { intensity: 700_000.0, range: 13.0, color: Color::srgb(1.0, 0.72, 0.42), ..default() }, Transform::from_xyz(10.9, 5.0, 5.0)));

    // --- шкафы, плита, холодильник вдоль стены слева
    k.block([-8.6, 2.1, -3.0], [2.8, 4.2, 8.0], &pale);
    k.block([-8.55, 4.3, -3.0], [3.0, 0.2, 8.2], &dark);
    k.block([-8.6, 4.6, 5.0], [2.9, 9.2, 3.2], &white);
    let steel = k.mats.add(StandardMaterial { base_color: Color::srgb(0.75, 0.76, 0.78), metallic: 0.9, perceptual_roughness: 0.3, ..default() });
    k.block([-7.08, 5.6, 3.8], [0.12, 2.4, 0.14], &steel);
    for z in [-6.0, -4.0, -2.0, 0.0] {
        k.block([-7.15, 3.6, z], [0.1, 0.1, 0.9], &steel);
    }
    k.block([-9.3, 9.0, -3.0], [1.6, 3.2, 8.0], &pale);

    // --- стол и скатерть
    let cloth_tex = pattern(&mut images, |u, v| {
        let (a, b) = ((u * 4.0).fract() < 0.5, (v * 4.0).fract() < 0.5);
        match (a, b) { (true, true) => [0.68, 0.06, 0.07], (false, false) => [0.95, 0.92, 0.86], _ => [0.85, 0.45, 0.42] }
    });
    let cloth = k.mats.add(StandardMaterial { base_color_texture: Some(cloth_tex), perceptual_roughness: 0.95, uv_transform: we::bevy::math::Affine2::from_scale(Vec2::splat(0.5)), ..default() });
    k.block([0.0, TABLE - 0.15, 0.0], [8.0, 0.3, 5.0], &cloth);
    for (at, size) in [([0.0, 3.2, 2.52], [8.0, 0.9, 0.05]), ([0.0, 3.2, -2.52], [8.0, 0.9, 0.05]), ([4.02, 3.2, 0.0], [0.05, 0.9, 5.0]), ([-4.02, 3.2, 0.0], [0.05, 0.9, 5.0])] {
        k.block(at, size, &cloth);
    }
    for (x, z) in [(3.6, 2.1), (-3.6, 2.1), (3.6, -2.1), (-3.6, -2.1)] {
        k.deco(Mesh::from(Cuboid::new(0.35, 3.45, 0.35)), &wood, Transform::from_xyz(x, 1.7, z));
        k.solid([x, 1.7, z], [0.7, 3.4, 0.7]);
    }
    // стулья: ступенька вниз
    let seat = k.mat(0.2, 0.36, 0.34, 0.9);
    for (x, z, yaw) in [(5.5, 0.4, 1.7f32), (-1.6, 4.1, 0.06), (1.9, -4.2, 3.3), (-5.5, -0.3, -1.6)] {
        let root = k.c.spawn(Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(yaw))).id();
        let mut parts = vec![k.solid([0.0, 1.24, 0.0], [2.1, 2.48, 2.1]), k.solid([0.0, 3.3, 0.98], [2.1, 2.7, 0.2])];
        let mut wooden = |at: [f32; 3], size: [f32; 3], m: &Handle<StandardMaterial>| parts.push(k.deco(tiled_box(size.into()), m, Transform::from_translation(at.into())));
        wooden([0.0, 2.2, 0.0], [2.1, 0.2, 2.1], &wood);
        wooden([0.0, 2.38, 0.0], [1.95, 0.2, 1.95], &seat);
        wooden([0.0, 4.2, 0.98], [2.1, 0.9, 0.14], &wood);
        for (a, b) in [(0.92, 0.92), (-0.92, 0.92), (0.92, -0.92), (-0.92, -0.92)] {
            let h = if b > 0.0 { 4.65 } else { 2.1 };
            wooden([a, h * 0.5, b], [0.17, h, 0.17], &wood);
        }
        for p in parts {
            k.c.entity(p).insert(ChildOf(root));
        }
    }
    // коробки с подарками под ёлкой: можно забраться
    let (red, green, gold) = (k.mat(0.7, 0.08, 0.1, 0.45), k.mat(0.08, 0.36, 0.2, 0.5), k.mats.add(StandardMaterial { base_color: Color::srgb(0.95, 0.72, 0.28), metallic: 0.7, perceptual_roughness: 0.3, ..default() }));
    for (at, s, m) in [([2.3, 0.6, 6.9], [1.8, 1.2, 1.4], &red), ([8.2, 0.45, 7.6], [1.2, 0.9, 1.2], &green), ([2.1, 1.5, 7.2], [1.0, 0.6, 0.9], &green)] {
        k.block(at, s, m);
        k.deco(Mesh::from(Cuboid::new(s[0] * 1.01, s[1] * 1.02, 0.14)), &gold, Transform::from_translation(at.into()));
        k.deco(Mesh::from(Cuboid::new(0.14, s[1] * 1.02, s[2] * 1.01)), &gold, Transform::from_translation(at.into()));
    }
    fir(&mut k, Vec3::new(4.3, 0.0, 7.2), &mut rng);

    table(&mut k, &mut rng, &white, &gold, &steel, &dark);
    hero(&mut k);
}

fn fir(k: &mut Kit, at: Vec3, rng: &mut Rng) {
    let (needle, trunk) = (k.mat(0.05, 0.24, 0.12, 0.9), k.mat(0.3, 0.18, 0.1, 0.9));
    k.deco(Mesh::from(Cylinder::new(0.14, 1.2)), &trunk, Transform::from_translation(at + Vec3::Y * 0.6));
    for i in 0..5 {
        let (r, y) = (1.35 - 0.24 * i as f32, 1.7 + 1.05 * i as f32);
        k.deco(Mesh::from(Cone { radius: r, height: 1.7 }), &needle, Transform::from_translation(at + Vec3::Y * y).with_rotation(Quat::from_rotation_y(i as f32)));
    }
    let bulb = k.meshes.add(Sphere::new(0.075).mesh().uv(12, 8));
    let ball = k.meshes.add(Sphere::new(0.14).mesh().uv(20, 12));
    let hue = [(6.0, 0.5, 0.3), (0.4, 4.0, 0.8), (0.5, 1.2, 6.0), (6.0, 3.4, 0.5)];
    for i in 0..44 {
        let f = i as f32 / 44.0;
        let y = 1.0 + 5.2 * f;
        let r = (1.42 - 1.28 * f) * rng.range(0.82, 1.0);
        let a = f * 34.0;
        let c = hue[i % 4];
        let m = k.mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(c.0, c.1, c.2), ..default() });
        k.c.spawn((Mesh3d(bulb.clone()), MeshMaterial3d(m), Transform::from_translation(at + Vec3::new(r * a.cos(), y, r * a.sin())), Garland(i as f32), NotShadowCaster));
        if i % 3 == 0 {
            let m = k.mats.add(StandardMaterial { base_color: [Color::srgb(0.8, 0.1, 0.12), Color::srgb(0.9, 0.7, 0.25), Color::srgb(0.2, 0.35, 0.8)][i / 3 % 3], metallic: 0.6, perceptual_roughness: 0.2, ..default() });
            k.c.spawn((Mesh3d(ball.clone()), MeshMaterial3d(m), Transform::from_translation(at + Vec3::new(r * (a + 0.5).cos(), y - 0.12, r * (a + 0.5).sin()))));
        }
    }
    let m = k.mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(9.0, 1.2, 0.8), ..default() });
    k.deco(Mesh::from(Sphere::new(0.2).mesh().ico(1).unwrap()), &m, Transform::from_translation(at + Vec3::Y * 6.9));
}

#[allow(clippy::too_many_arguments)]
fn table(k: &mut Kit, rng: &mut Rng, white: &Handle<StandardMaterial>, gold: &Handle<StandardMaterial>, steel: &Handle<StandardMaterial>, dark: &Handle<StandardMaterial>) {
    let y = TABLE;
    let china = k.mats.add(StandardMaterial { base_color: Color::srgb(0.93, 0.93, 0.9), perceptual_roughness: 0.18, ..default() });
    let glass = k.mats.add(StandardMaterial { base_color: Color::srgba(0.8, 0.9, 1.0, 0.28), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.05, reflectance: 0.8, ..default() });
    let plate = [[0.0, 0.0], [0.42, 0.0], [0.72, 0.05], [0.74, 0.07], [0.42, 0.035], [0.0, 0.03]];
    for (x, z) in [(-2.9, 1.5), (-2.7, -1.6), (2.9, -1.5), (2.7, 1.55)] {
        k.dish(&plate, &china, Vec3::new(x, y, z), 0.0, true);
    }
    // миска оливье
    let bowl = [[0.0, 0.0], [0.4, 0.0], [0.75, 0.28], [0.9, 0.6], [0.94, 0.6], [0.94, 0.56], [0.78, 0.24], [0.42, -0.02], [0.0, -0.02]];
    let bowl_at = Vec3::new(-1.5, y + 0.03, -0.9);
    k.dish(&bowl[..5], &china, bowl_at, 0.0, true);
    let salad = k.mat(0.9, 0.86, 0.68, 0.8);
    k.dish(&[[0.86, 0.5], [0.6, 0.66], [0.3, 0.74], [0.0, 0.76]], &salad, bowl_at, 0.0, true);
    // бокалы и бутылка: падают
    let flute = [[0.0, 0.0], [0.2, 0.0], [0.2, 0.03], [0.03, 0.06], [0.03, 0.5], [0.14, 0.62], [0.16, 1.15], [0.12, 1.2], [0.0, 1.2]];
    for (x, z) in [(-2.1, 1.75), (-1.95, -1.9), (2.1, -1.8), (2.0, 1.85)] {
        k.dish(&flute, &glass, Vec3::new(x, y + 0.01, z), 6.0, false);
    }
    let green = k.mats.add(StandardMaterial { base_color: Color::srgb(0.03, 0.12, 0.05), perceptual_roughness: 0.12, ..default() });
    let b = k.dish(&[[0.0, 0.0], [0.24, 0.0], [0.25, 0.05], [0.25, 0.85], [0.1, 1.3], [0.09, 1.62], [0.0, 1.62]], &green, Vec3::new(0.6, y + 0.01, -1.9), 40.0, false);
    let foil = k.deco(lathe(&[[0.115, 1.2], [0.11, 1.64], [0.0, 1.66]]), gold, Transform::default());
    k.c.entity(foil).insert(ChildOf(b));
    // свеча
    let wax = k.mat(0.95, 0.9, 0.78, 0.5);
    k.dish(&[[0.0, 0.0], [0.14, 0.0], [0.14, 0.7], [0.0, 0.7]], &wax, Vec3::new(1.4, y, 0.2), 0.0, true);
    let flame = k.mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(14.0, 6.5, 1.6), ..default() });
    k.c.spawn((Mesh3d(k.meshes.add(Sphere::new(0.06).mesh().uv(12, 10))), MeshMaterial3d(flame), Transform::from_xyz(1.4, y + 0.82, 0.2).with_scale(Vec3::new(1.0, 2.1, 1.0)), NotShadowCaster));

    // --- съедобное и не очень
    let food = |k: &mut Kit, name: &'static str, mesh: Handle<Mesh>, m: &Handle<StandardMaterial>, t: Transform, shape: Option<Shape>, kg: f32, size: f32| {
        let mut e = k.c.spawn((Food { name, size, kg }, Mesh3d(mesh), MeshMaterial3d(m.clone()), t, Body::rigid().mass(kg), PhysMaterial::WOOD));
        if let Some(s) = shape {
            e.insert(s);
        }
        e.id()
    };
    let (pea_m, carrot_m, olive_m, sausage_m) = (k.mat(0.35, 0.62, 0.12, 0.4), k.mat(0.95, 0.42, 0.08, 0.5), k.mat(0.08, 0.07, 0.09, 0.2), k.mat(0.85, 0.42, 0.4, 0.5));
    let pea = k.meshes.add(Sphere::new(0.075).mesh().uv(14, 9));
    for i in 0..26 {
        let a = rng.range(0.0, std::f32::consts::TAU);
        let (x, z) = if i < 12 { (-0.1 + 0.5 * a.cos(), -0.5 + 0.6 * a.sin()) } else { (rng.range(-3.6, 3.6), rng.range(-2.2, 2.2)) };
        food(k, "горошек", pea.clone(), &pea_m, Transform::from_xyz(x, y + 0.25, z), Some(Shape::Ball(0.075)), 1.0, 0.075);
    }
    let cube = k.meshes.add(Cuboid::new(0.17, 0.17, 0.17));
    // последние десять закатились на пол: упавшему рано тоже надо есть
    for i in 0..26 {
        let p = if i < 16 { Vec3::new(rng.range(-3.6, 3.6), y + 0.3, rng.range(-2.2, 2.2)) } else { Vec3::new(rng.range(6.8, 9.0), 0.3, rng.range(-7.0, 3.0)) };
        let t = Transform::from_translation(p).with_rotation(Quat::from_rotation_y(rng.f() * 3.0));
        if i % 2 == 0 { food(k, "морковка", cube.clone(), &carrot_m, t, None, 2.0, 0.1) } else { food(k, "колбаса", cube.clone(), &sausage_m, t, None, 2.0, 0.1) };
    }
    let olive = k.meshes.add(Capsule3d::new(0.09, 0.07).mesh().longitudes(16).latitudes(8));
    for _ in 0..8 {
        food(k, "маслина", olive.clone(), &olive_m, Transform::from_xyz(rng.range(-3.5, 3.5), y + 0.4, rng.range(-2.1, 2.1)), None, 2.0, 0.1);
    }
    let mandarin_m = k.mat(1.0, 0.45, 0.05, 0.55);
    let mandarin = k.meshes.add(Sphere::new(0.2).mesh().uv(24, 14));
    for (x, z) in [(3.3f32, 0.3f32), (3.45, -0.15), (3.0, 0.0), (5.6, 0.2), (7.2, -3.0), (2.0, 5.6), (8.6, 0.8), (7.8, -5.6), (-3.2, 6.8), (0.4, 0.3), (3.6, -6.6)] {
        let h = if x == 5.6 { 3.0 } else if x > 5.0 || z.abs() > 4.0 || x < 1.0 { 0.4 } else { y + 0.4 };
        food(k, "мандарин", mandarin.clone(), &mandarin_m, Transform::from_xyz(x, h, z), Some(Shape::Ball(0.2)), 8.0, 0.2);
    }
    // вилки
    for (x, z, yaw) in [(-3.65, 0.7, 0.1f32), (2.0, -0.9, 1.9)] {
        let mesh = fork();
        let h = k.meshes.add(mesh);
        food(k, "вилка", h, steel, Transform::from_xyz(x, y + 0.12, z).with_rotation(Quat::from_rotation_y(yaw)), Some(Shape::Box(Vec3::new(0.08, 0.025, 0.5))), 14.0, 0.3);
    }
    // дедушкины очки
    let mut frame = Mesh::from(Torus { minor_radius: 0.018, major_radius: 0.16 }).translated_by(Vec3::X * 0.19);
    frame.merge(&Mesh::from(Torus { minor_radius: 0.018, major_radius: 0.16 }).translated_by(Vec3::NEG_X * 0.19)).unwrap();
    frame.merge(&Mesh::from(Cuboid::new(0.08, 0.03, 0.03))).unwrap();
    for x in [-0.36, 0.36] {
        frame.merge(&Mesh::from(Cuboid::new(0.025, 0.035, 0.6)).translated_by(Vec3::new(x, 0.0, 0.3))).unwrap();
    }
    let frame = k.meshes.add(frame);
    food(k, "дедушкины очки", frame, dark, Transform::from_xyz(3.0, y + 0.2, 0.75).with_rotation(Quat::from_rotation_y(0.6)), Some(Shape::Box(Vec3::new(0.36, 0.03, 0.3))), 6.0, 0.35);
    // пульт на полу и пробка
    let remote = k.meshes.add(Cuboid::new(0.3, 0.12, 0.95));
    food(k, "пульт от телевизора", remote, dark, Transform::from_xyz(4.4, 0.3, 4.4).with_rotation(Quat::from_rotation_y(0.7)), None, 14.0, 0.45);
    let cork_m = k.mat(0.75, 0.58, 0.38, 0.9);
    let cork = k.meshes.add(Cylinder::new(0.1, 0.24));
    food(k, "пробка", cork, &cork_m, Transform::from_xyz(1.1, y + 0.3, -1.3), None, 0.8, 0.12);
    // поднос, на котором его принесли
    k.dish(&[[0.0, 0.0], [0.9, 0.0], [1.05, 0.05], [1.06, 0.07], [0.9, 0.03], [0.0, 0.03]], white, Vec3::new(0.0, y, 1.0), 0.0, true);
}

fn fork() -> Mesh {
    let mut m = Mesh::from(Cuboid::new(0.06, 0.03, 0.62)).translated_by(Vec3::Z * 0.19);
    m.merge(&Mesh::from(Cuboid::new(0.16, 0.03, 0.12)).translated_by(Vec3::NEG_Z * 0.17)).unwrap();
    for i in 0..4 {
        m.merge(&Mesh::from(Cuboid::new(0.022, 0.025, 0.28)).translated_by(Vec3::new(-0.066 + 0.044 * i as f32, 0.0, -0.36))).unwrap();
    }
    m
}

fn hero(k: &mut Kit) {
    let aspic = k.mats.add(StandardMaterial {
        base_color: Color::srgba(0.86, 0.5, 0.16, 0.58),
        emissive: LinearRgba::rgb(0.05, 0.02, 0.004),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.12,
        reflectance: 0.75,
        cull_mode: Some(Face::Back),
        ..default()
    });
    let at = Vec3::new(0.0, TABLE + 0.05 + HALF.y, 1.0);
    k.c.spawn((Jelly, Mesh3d(k.meshes.add(mould(HALF))), MeshMaterial3d(aspic), Transform::from_translation(at), Body::soft().cells(4), PhysMaterial { density: 700.0, friction: 0.55, stiffness: 0.33, damping: 0.8, ..PhysMaterial::JELLY }));
    let part = |k: &mut Kit, mesh: Mesh, m: &Handle<StandardMaterial>, p: [f32; 3], turn: Quat| {
        let e = k.deco(mesh, m, Transform::from_translation(at));
        k.c.entity(e).insert(Inside { at: p.into(), turn, pull: 1.0, from: at, own: true });
    };
    let (egg, yolk, pupil) = (k.mat(0.97, 0.96, 0.92, 0.35), k.mat(1.0, 0.68, 0.12, 0.5), k.mat(0.03, 0.03, 0.04, 0.15));
    // глаза: половинки яйца, желток, маслина. Смотрит в -Z
    let face = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for x in [-0.36f32, 0.36] {
        let tilt = Quat::from_rotation_y(-x * 0.7);
        part(k, Mesh::from(Sphere::new(0.19).mesh().uv(28, 16)).scaled_by(Vec3::new(0.92, 0.45, 1.12)), &egg, [x, 0.28, -0.86], tilt * face);
        part(k, Mesh::from(Sphere::new(0.115).mesh().uv(24, 14)).scaled_by(Vec3::new(1.0, 0.5, 1.0)), &yolk, [x, 0.28, -0.97], tilt * face);
        part(k, Mesh::from(Sphere::new(0.062).mesh().uv(18, 10)).scaled_by(Vec3::new(1.0, 0.6, 1.0)), &pupil, [x * 0.92, 0.26, -1.0], tilt * face);
    }
    // рот: ломтик моркови дугой
    let carrot = k.mat(0.95, 0.38, 0.06, 0.5);
    part(k, arc(0.17, 0.032), &carrot, [0.0, -0.22, -0.97], Quat::IDENTITY);
    // начинка: мясо, морковь, зелень
    let (meat, herb) = (k.mat(0.5, 0.25, 0.17, 0.8), k.mat(0.12, 0.42, 0.1, 0.8));
    let mut rng = Rng::new(5);
    for i in 0..16 {
        let p = [rng.range(-0.6, 0.6), rng.range(-0.75, 0.6), rng.range(-0.45, 0.65)];
        let turn = Quat::from_euler(EulerRot::XYZ, rng.f() * 3.0, rng.f() * 3.0, rng.f() * 3.0);
        match i % 4 {
            0 | 1 => part(k, Mesh::from(Sphere::new(0.1).mesh().ico(2).unwrap()).scaled_by(Vec3::new(1.5, 0.45, 0.8)), &meat, p, turn),
            2 => part(k, Mesh::from(Cylinder::new(0.09, 0.03)), &carrot, p, turn),
            _ => part(k, Mesh::from(Cuboid::new(0.15, 0.012, 0.05)), &herb, p, turn),
        }
    }
    // веточка петрушки на макушке
    for a in 0..5 {
        let turn = Quat::from_rotation_y(a as f32 * 1.256) * Quat::from_rotation_z(0.75);
        part(k, Mesh::from(Sphere::new(0.07).mesh().ico(1).unwrap()).scaled_by(Vec3::new(1.4, 0.3, 0.7)), &herb, [0.13 * (a as f32 * 1.256).cos(), 1.0, 0.13 * (a as f32 * 1.256).sin()], turn);
    }
}

/// Улыбка: дуга вниз в плоскости XY.
fn arc(r: f32, thick: f32) -> Mesh {
    let n = 9;
    let mut m: Option<Mesh> = None;
    for i in 0..n {
        let a = std::f32::consts::PI * (1.12 + 0.76 * i as f32 / (n - 1) as f32);
        let s = Mesh::from(Sphere::new(thick).mesh().uv(12, 8)).translated_by(Vec3::new(r * a.cos(), r * a.sin() + r * 0.6, 0.0));
        match &mut m {
            Some(m) => m.merge(&s).unwrap(),
            None => m = Some(s),
        }
    }
    m.unwrap()
}

fn twinkle(time: Res<Time>, mut q: Query<(&Garland, &mut Transform)>) {
    for (g, mut t) in &mut q {
        let on = (time.elapsed_secs() * 1.6 + g.0 * 0.8).sin();
        t.scale = Vec3::splat(0.65 + 0.45 * on.max(-0.4));
    }
}
