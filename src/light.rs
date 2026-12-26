//! Свет, посчитанный заранее (tools/light.py): рассеянный и отражения. На компьютере ещё и свечение ярких мест.
use crate::kitchen::Kit;
use we::bevy::camera::{Exposure, Hdr};
use we::bevy::light::EnvironmentMapLight;
use we::bevy::post_process::bloom::Bloom;
use we::bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use we::prelude::*;
use we::advanced::{BakedLight, BakedLightAsset, QualityGovernor};

pub fn build(app: &mut App) {
    app.add_systems(Startup, load).add_systems(Update, shine);
}

fn load(mut commands: Commands, assets: Res<AssetServer>, cfg: Res<RunConfig>) {
    if cfg.get("gi").as_deref() != Some("0") {
        commands.insert_resource(BakedLight { intensity: 1.25, ..BakedLight::new(assets.load("kitchen.wegi")) });
    }
}

/// Файл пришёл: ровный свет больше не нужен, обычным материалам (холодец, пёс, хозяйка) тот же куб отражений.
fn shine(mut commands: Commands, gov: Res<QualityGovernor>, light: Option<Res<BakedLight>>, files: Res<Assets<BakedLightAsset>>, mut air: ResMut<Atmosphere>, cam: Query<Entity, With<WalkerCamera>>, mut done: Local<bool>, mut seen: Local<u8>) {
    let (false, Some(cam), Some(a)) = (*done, cam.iter().next(), light.as_ref().and_then(|l| files.get(&l.asset))) else { return };
    // картинки должны успеть попасть на видеокарту, иначе на кадр отражений нет и материалы собираются заново
    *seen += 1;
    if *seen < 4 {
        return;
    }
    *done = true;
    air.ambient_brightness = 0.0;
    commands.entity(cam).insert(EnvironmentMapLight { diffuse_map: a.diffuse.clone(), specular_map: a.specular.clone(), intensity: 0.7, ..default() }).insert(Exposure { ev100: 9.0 });
    if ["mac", "desktop"].iter().any(|p| gov.profile().id.starts_with(p)) {
        commands.entity(cam).insert((Hdr, ColorGrading::with_identical_sections(ColorGradingGlobal { post_saturation: 1.0, ..default() }, ColorGradingSection { contrast: 1.015, ..default() }), Bloom { intensity: 0.08, ..Bloom::NATURAL }));
    }
}
