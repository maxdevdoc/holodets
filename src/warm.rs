//! Первый запуск на телефоне: Safari собирает каждый шейдер при первом рисовании, по 1–4 секунды стоп-кадра.
//! Поэтому всё, что появится потом (пёс, хозяйка, ломтики, стрелки), рисуется под заставкой, а видов материалов
//! держим мало: цвет вершин есть у всех сеток, вырезание по прозрачности у всех персонажей.
use crate::guide::Pointer;
use crate::hostess::{Served, She};
use we::bevy::asset::RenderAssetUsages;
use we::bevy::camera::visibility::{NoFrustumCulling, VisibilitySystems};
use we::bevy::light::cluster::GlobalClusterSettings;
use we::bevy::light::EnvironmentMapLight;
use we::bevy::app::PostUpdate;
use we::bevy::mesh::skinning::SkinnedMesh;
use we::bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};
use we::bevy::time::Real;
use we::advanced::QualityGovernor;
use we::prelude::*;

/// Нарисован под заставкой, хотя сейчас за кадром или спрятан.
#[derive(Component)]
struct Early;

/// Одетых сеток у пса и хозяйки.
const SKINS: usize = 5;

#[derive(Resource, Default)]
pub struct Warm {
    pub done: bool,
    calm: u32,
    waited: f32,
}

pub fn build(app: &mut App) {
    app.init_resource::<Warm>().add_systems(Startup, fewer).add_systems(Update, sky).add_systems(PostUpdate, (alike, early).chain().before(VisibilitySystems::VisibilityPropagate));
}

/// Ламп мало, их раскладка на процессоре дешевле пяти лишних шейдеров.
fn fewer(gov: Res<QualityGovernor>, cfg: Res<RunConfig>, set: Option<ResMut<GlobalClusterSettings>>) {
    let phone = ["iphone", "android"].iter().any(|p| gov.profile().id.starts_with(p));
    if let (true, None, Some(mut s)) = (phone, cfg.get("gpucluster"), set) {
        s.gpu_clustering = None;
    }
}

/// Отражения есть с первого кадра (чёрные, пока не пришёл kitchen.wegi): иначе все материалы собираются дважды.
fn sky(mut commands: Commands, mut images: ResMut<Assets<Image>>, cam: Query<Entity, Added<WalkerCamera>>) {
    for e in &cam {
        let mut cube = Image::new_fill(Extent3d { width: 1, height: 1, depth_or_array_layers: 6 }, TextureDimension::D2, &[0; 8], TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD);
        cube.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
        let cube = images.add(cube);
        commands.entity(e).insert_if_new(EnvironmentMapLight { diffuse_map: cube.clone(), specular_map: cube, intensity: 0.0, ..default() });
    }
}

/// Одинаковый набор свойств у сеток и материалов: один шейдер вместо двух.
#[allow(clippy::type_complexity)]
fn alike(new: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, Option<&SkinnedMesh>), Added<Mesh3d>>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    for (m, mat, skin) in &new {
        if skin.is_some() {
            if mats.get(&mat.0).is_some_and(|x| x.alpha_mode == AlphaMode::Opaque)
                && let Some(mut x) = mats.get_mut(&mat.0)
            {
                x.alpha_mode = AlphaMode::Mask(0.0);
            }
        } else if meshes.get(&m.0).is_some_and(|x| !x.contains_attribute(Mesh::ATTRIBUTE_COLOR))
            && let Some(mut x) = meshes.get_mut(&m.0)
        {
            let n = x.count_vertices();
            x.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; n]);
        }
    }
}

/// Пока висит заставка, рисуется всё, и спрятанное тоже; потом всё как было. Движок считает сцену готовой, не дожидаясь
/// текстур персонажей, а без них персонажа не рисуют, поэтому заставка своя (`#cold` в index.html).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn early(
    mut commands: Commands,
    time: Res<Time<Real>>,
    ready: Res<SceneReady>,
    server: Res<AssetServer>,
    mats: Res<Assets<StandardMaterial>>,
    mut warm: ResMut<Warm>,
    skins: Query<&MeshMaterial3d<StandardMaterial>, With<SkinnedMesh>>,
    far: Query<Entity, (With<Mesh3d>, Without<NoFrustumCulling>)>,
    mut hidden: Query<&mut Visibility, we::bevy::prelude::Or<(With<She>, With<Served>, With<Pointer>)>>,
    shown: Query<Entity, With<Early>>,
) {
    if warm.done {
        return;
    }
    let here = |h: &Handle<Image>| server.get_load_state(h).is_none_or(|s| s.is_loaded());
    let dressed = skins.iter().filter(|m| mats.get(&m.0).is_some_and(|m| m.normal_map_texture.as_ref().is_some_and(here) && m.base_color_texture.as_ref().is_none_or(here))).count();
    if ready.0 {
        // кадры идут ровно: ничего больше не собирается
        let dt = time.delta_secs();
        warm.calm = if dressed >= SKINS && dt < 0.1 { warm.calm + 1 } else { 0 };
        warm.waited += dt;
        warm.done = warm.calm > 12 || warm.waited > 25.0;
    }
    for mut v in &mut hidden {
        *v = if warm.done { Visibility::Hidden } else { Visibility::Visible };
    }
    if warm.done {
        for e in &shown {
            commands.entity(e).remove::<(NoFrustumCulling, Early)>();
        }
        uncover();
    } else {
        for e in &far {
            commands.entity(e).insert((NoFrustumCulling, Early));
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = "export function uncover() { const c = document.getElementById('cold'); if (c) { c.style.opacity = '0'; c.style.pointerEvents = 'none'; setTimeout(() => c.remove(), 350); } }")]
extern "C" {
    fn uncover();
}

#[cfg(not(target_arch = "wasm32"))]
fn uncover() {}
