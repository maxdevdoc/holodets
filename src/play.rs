//! Правила: ползти по столу, впитывать всё, во что вляпался, не попасться псу и уйти в дверь до курантов.
use crate::jelly::{HALF, Inside, Jelly, State, View, grow};
use crate::kitchen::{Door, ROOM};
use we::advanced::Physics;
use we::prelude::*;

/// Что можно впитать.
#[derive(Component, Clone)]
pub struct Food {
    pub name: &'static str,
    /// Полуразмер.
    pub size: f32,
    pub kg: f32,
}

/// До полуночи, с.
const NIGHT: f32 = 300.0;

/// Легче этого дверь не выдавить, кг.
pub const NEED: f32 = 10.0;
/// CC BY требует называть авторов в самой игре; полный список в ASSETS.md.
const CREDITS: &str = "Модели Sketchfab (CC BY 4.0, изменены): пёс Tim0, еда и скатерть lavaslow, торт topfrank2013, холодильник crazyshroomz, ёлка rhcreations, мандарин LittleNinja, подарки Multipainkiller_Studio, стекло и нож Helindu. Хозяйка: Microsoft Rocketbox (MIT). Остальное CC0: Poly Haven, OpenGameArt.";

#[derive(Resource, Default)]
pub struct Game {
    left: f32,
    pub on: bool,
    eaten: Vec<(&'static str, u32)>,
    pub count: u32,
    /// Съедено, кг.
    pub kg: f32,
    /// Укусы, и что от холодца ничего не осталось.
    pub bites: u32,
    pub eaten_up: bool,
    /// Сколько раз вляпался.
    pub stuck: u32,
    told_cream: bool,
    falls: u32,
    steps: u32,
    pub over: bool,
    said: f32,
    door_said: f32,
    /// Автопилот: писать звуки в консоль, чтобы свести их с видео.
    log: bool,
}

pub fn build(app: &mut App) {
    app.insert_resource(Game { left: NIGHT, ..default() })
        .add_systems(Startup, start)
        .add_systems(Update, (menus, absorb, sounds, trail, door, clock).chain());
}

fn start(mut commands: Commands, mut ui: ResMut<Ui>, mut mixer: ResMut<Mixer>, mut game: ResMut<Game>, cfg: Res<RunConfig>, mut view: ResMut<View>) {
    game.log = cfg.get("pilot").is_some();
    commands.spawn(SoundFile::music("music.wav").volume(0.16));
    mixer.preload(&["swish0.wav", "swish1.wav", "swish2.wav", "splat.wav", "boing.wav", "gulp.wav", "chime.wav", "creak.wav", "bark.wav", "bite.wav", "step1.wav", "step2.wav", "step3.wav", "step4.wav", "open.wav", "close.wav", "chop.wav", "fridge.wav"]);
    ui.menu_button(true);
    ui.action("jump", KeyCode::Space, "Прыг");
    ui.style(
        ".we-panel{background:#2a1512;color:#f7ead8}.we-panel h2{font-size:30px}.we-panel p{color:#dcc4a8}\
         .we-buttons button{background:#a3231d}.we-buttons button:hover{background:#c1302a}\
         .we-label[data-id=clock]{font-size:26px;font-weight:700;font-variant-numeric:tabular-nums}\
         .we-label[data-id=door]{font-size:19px;font-weight:700;color:#ffd27a}.we-label[data-id=she]{font-size:22px;font-weight:700;color:#ffb59e}\
         .we-act[data-id=jump]{width:92px;height:92px;font-size:17px;right:22px!important;bottom:30px!important;background:rgba(163,35,29,.7)}\
         .we-panel[data-id=title]{margin-right:auto;margin-left:5vw;max-width:46vw}.we-shade:has([data-id=title]){background:rgba(4,6,10,.12)}\
         #we-flash,#we-jump{display:none!important}",
    );
    if cfg.get("play").is_some() || cfg.run.is_some() && cfg.get("title").is_none() {
        game.on = true;
    } else {
        view.show = true;
        ui.open(
            Panel::new("title", "Холодец сбежал")
                .text("Доползите по столам до двери и наберите 10 кг: она тугая. На полу пёс.\n\nСлышите шаги? Идёт хозяйка. Пока смотрит, замрите. Не лезьте в торт и не грейтесь у свечей.\n\nWASD или левый палец: ползти. Держать пробел или «Прыг»: прыжок.")
                .button("go", "Сбежать"),
        );
    }
}

pub fn sfx(c: &mut Commands, game: &Game, name: &'static str, volume: f32, pitch: f32) {
    if game.log {
        we::bevy::log::info!("sfx {name} {volume:.2} {pitch:.2}");
    }
    c.spawn(SoundFile::once(name).volume(volume).pitch(pitch));
}

/// Мокрые следы: высыхают (сжимаются) за десять секунд.
#[derive(Component)]
struct Wet(f32, f32);

fn trail(mut commands: Commands, time: Res<Time>, s: Res<State>, game: Res<Game>, rays: Rays, mut look: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>, mut cream: Local<Option<Handle<StandardMaterial>>>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut wet: Query<(Entity, &mut Wet, &mut Transform), (Without<Walker>, Without<Mover>)>) {
    for (e, mut w, mut t) in &mut wet {
        w.0 += time.delta_secs() / 10.0;
        let k = w.1 * (1.0 - w.0 * w.0).max(0.0).sqrt();
        t.scale = Vec3::new(k, 1.0, k);
        if w.0 >= 1.0 {
            commands.entity(e).despawn();
        }
    }
    let size = if s.landed > 4.5 { 1.0 + s.landed * 0.05 } else if s.crawled && game.steps % 2 == 0 { 0.6 } else { return };
    let Some(hit) = rays.cast(s.at, Vec3::NEG_Y, HALF.y * s.grown + 0.5) else { return };
    let (mesh, mat) = look.get_or_insert_with(|| {
        let m = StandardMaterial { base_color: Color::srgba(0.75, 0.4, 0.12, 0.3), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.06, reflectance: 0.9, ..default() };
        (meshes.add(Cylinder::new(HALF.x, 0.002)), mats.add(m))
    });
    let mat = if s.mess > 0.25 {
        let [r, g, b] = s.mess_colour;
        cream.get_or_insert_with(|| mats.add(StandardMaterial { base_color: Color::srgba(r, g, b, 0.8), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.4, ..default() }))
    } else {
        mat
    };
    let lift = 0.004 + 0.0015 * (game.steps % 8) as f32;
    let k = size * s.grown;
    commands.spawn((Wet(0.0, k), Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), NotShadowCaster, Transform::from_translation(hit.point + hit.normal * lift).with_rotation(Quat::from_rotation_arc(Vec3::Y, hit.normal)).with_scale(Vec3::new(k, 1.0, k))));
}

fn menus(mut view: ResMut<View>, mut ui: ResMut<Ui>, mut mixer: ResMut<Mixer>, game: Res<Game>, mut intro: ResMut<crate::intro::Intro>, mut hood: ResMut<crate::guide::Hood>, cfg: Res<RunConfig>, warm: Res<crate::warm::Warm>, time: Res<Time<we::bevy::time::Real>>, mut waited: Local<f32>) {
    // ?title=1: проверка без пальца, титул сам уходит в пролёт
    let test = cfg.get("title").is_some() && view.show && warm.done;
    *waited += if test { time.delta_secs() } else { 0.0 };
    let auto = test && *waited > 2.0;
    if ui.clicked("go") || auto {
        intro.on = true;
        view.show = false;
        ui.close();
    }
    if ui.clicked("again") {
        restart();
    }
    if ui.clicked("authors") {
        let back = if game.on && !game.over { ("resume", "Дрожать дальше") } else { ("again", "Ещё раз") };
        ui.open(Panel::new("authors", "Авторы").text(CREDITS).button(back.0, back.1));
    }
    if ui.clicked("resume") {
        ui.close();
    }
    if ui.clicked("hood") {
        hood.0 = !hood.0;
        ui.close();
    }
    if let Some(v) = ui.slider("volume") {
        mixer.master = v;
    }
    if ui.menu_requested() && game.on {
        ui.open(Panel::new("pause", "Холодец застыл").text(&bag(&game)).closable().slider("volume", "Громкость", mixer.master).button("resume", "Дрожать дальше").button("again", "Заново").button("hood", if hood.0 { "Закрыть капот" } else { "Что под капотом" }).button("authors", "Авторы моделей"));
    }
}

fn bag(g: &Game) -> String {
    if g.eaten.is_empty() {
        return "Внутри пока только то, что положила бабушка.".into();
    }
    format!("Внутри: {}.", g.eaten.iter().map(|(n, c)| if *c > 1 { format!("{n} ×{c}") } else { n.to_string() }).collect::<Vec<_>>().join(", "))
}

/// Коснулся: предмет уходит внутрь, тело растёт.
pub fn absorb(mut commands: Commands, mut phys: ResMut<Physics>, mut s: ResMut<State>, mut game: ResMut<Game>, mut ui: ResMut<Ui>, jelly: Query<Entity, With<Jelly>>, food: Query<(Entity, &Food, &Transform)>) {
    let Some(me) = jelly.iter().next() else { return };
    let Some(body) = phys.soft.iter_mut().flatten().find(|b| b.entity == me).map(|b| &mut b.body) else { return };
    if !game.on || game.over {
        return;
    }
    let (lo, hi) = body.aabb();
    let mut taken = 0;
    for (e, f, t) in &food {
        let p = t.translation;
        let m = Vec3::splat(f.size * 0.6 + 0.04);
        if p.cmplt(lo - m).any() || p.cmpgt(hi + m).any() || taken > 0 {
            continue;
        }
        // до поверхности: ближайший узел решётки, грубо, но тело и само дрожит
        let near = body.x.iter().map(|x| x.distance(p)).fold(f32::MAX, f32::min);
        let reach = HALF.x * s.grown * 0.33 + f.size;
        // мелочь впитывается сразу, большое только большим
        if near > reach || f.size > 0.33 * s.grown + 0.1 {
            continue;
        }
        if s.mess > 0.35 {
            if !game.told_cream {
                game.told_cream = true;
                ui.toast("Вы скользкие. Пока не обсохнете, ничего не прилипнет", 3.0);
            }
            return;
        }
        taken += 1;
        let n = game.count;
        let r = move |k: u32| ((n * 7 + k * 13) as f32 * 12.9898).sin() * 43758.547 % 1.0;
        let at = Vec3::new(r(1) * 0.55, r(2) * 0.55 - 0.05, r(3) * 0.4 + 0.15);
        // вес копится честно, а размер упирается в полтора: дальше он не пролез бы по столу
        let by = 1.0 + 0.3 * f.size * (1.0 - (s.grown - 1.0) / 0.5).max(0.0);
        grow(body, by, at, f.kg * 0.6);
        s.grown *= by;
        game.kg += 0.035 * f.kg;
        // лёгкий «ам»
        let c = body.centroid();
        for i in 0..body.x.len() {
            let d = body.x[i] - c;
            body.v[i] += d * 2.2;
        }
        let from = p;
        let turn = Quat::from_rotation_y(r(4) * 3.0) * Quat::from_rotation_x(r(5) * 2.0);
        commands.entity(e).remove::<(Food, Body, Shape, PhysMaterial, Velocity)>().insert(Inside { at, turn, pull: 0.0, from, own: false });
        game.count += 1;
        match game.eaten.iter_mut().find(|x| x.0 == f.name) {
            Some(x) => x.1 += 1,
            None => {
                game.eaten.push((f.name, 1));
                let line = match f.name {
                    "морковка" => "Морковка. Была в оливье, теперь в вас.",
                    "огурец" => "Огурец. Хрустит уже внутри.",
                    "огурец целиком" => "Огурец целиком. Смело.",
                    "вилка" => "Вилка. Немного колется.",
                    "дедушкины очки" => "Дедушкины очки. Он их ещё поищет.",
                    "мандарин" => "Мандарин. Пахнет праздником.",
                    "лимон" => "Лимон. Кисло, но с холодцом можно.",
                    "гранат" => "Гранат. Внутри кто-то красивый.",
                    "луковица" => "Луковица. Не плачьте.",
                    "круассан" => "Круассан. Вы теперь международный.",
                    "шпроты" => "Шпроты. Вместе с банкой.",
                    "сгущёнка" => "Сгущёнка. Соседство спорное.",
                    "пульт от телевизора" => "Пульт. Где-то сменился канал.",
                    _ => "Впитано.",
                };
                // одна реплика за раз
                if game.said <= 0.0 {
                    game.said = 2.6;
                    ui.toast(line, 2.6);
                }
            }
        }
        sfx(&mut commands, &game, "gulp.wav", 0.3, 1.25 - 0.9 * f.size);
    }
}

fn sounds(mut commands: Commands, s: Res<State>, mut game: ResMut<Game>, mut ui: ResMut<Ui>) {
    if !game.on {
        return;
    }
    if s.crawled {
        game.steps += 1;
        // через шаг и каждый раз чуть иначе: ровный повтор утомляет
        if game.steps % 2 == 0 {
            let k = game.steps as usize / 2;
            sfx(&mut commands, &game, ["swish0.wav", "swish1.wav", "swish2.wav"][k * 5 % 3], 0.1 + 0.02 * (k % 3) as f32, (1.0 + 0.05 * (k % 5) as f32) / s.grown);
        }
    }
    if s.jumped {
        sfx(&mut commands, &game, "boing.wav", 0.25, 1.0 / s.grown);
    }
    if s.landed > 4.5 {
        sfx(&mut commands, &game, "splat.wav", (s.landed / 22.0).min(0.5), 1.1 / s.grown);
        if s.landed > 9.0 {
            game.falls += 1;
        }
        // на полу говорит подсказка (guide.rs)
        if s.landed > 9.0 && s.at.y > 1.5 {
            let lines = ["ШЛЁП.", "Больно не было. Костей нет.", "Из телевизора: «Что это было?»", "Бабушка бы не одобрила.", "Форма потеряна, достоинство тоже."];
            ui.toast(lines[(game.falls as usize - 1) % lines.len()], 2.2);
        }
    }
}

pub fn weight(g: &Game) -> f32 {
    1.2 + g.kg
}

pub fn door(mut commands: Commands, time: Res<Time>, s: Res<State>, mut game: ResMut<Game>, mut ui: ResMut<Ui>, mut q: Query<(&mut Door, &mut Transform)>) {
    let Some((mut d, mut t)) = q.iter_mut().next() else { return };
    game.door_said -= time.delta_secs();
    let near = s.at.y < 2.5 && s.at.x > ROOM[0] + 0.1 - HALF.x * s.grown - 0.5 && (s.at.z - 5.0).abs() < 1.9;
    if d.open == 0.0 && near && game.door_said <= 0.0 {
        let kg = weight(&game);
        game.door_said = 3.0;
        sfx(&mut commands, &game, "creak.wav", 0.5, if kg < NEED { 1.4 } else { 0.9 });
        if kg < NEED {
            ui.toast(&format!("Дверь тугая. Нужно {NEED} кг, а в вас {kg:.1}"), 2.8);
        } else {
            d.open = 0.001;
        }
    }
    if d.open > 0.0 && d.open < 1.0 {
        d.open = (d.open + time.delta_secs() / 0.9).min(1.0);
    }
    let k = 1.0 - d.open;
    *t = Door::at(1.0 - k * k);
}

#[allow(clippy::too_many_arguments)]
fn clock(mut commands: Commands, time: Res<Time>, mut game: ResMut<Game>, mut ui: ResMut<Ui>, s: Res<State>, cfg: Res<RunConfig>, h: Res<crate::hostess::Hostess>, mut told: Local<bool>, mut fps: Local<f32>) {
    let dt = time.delta_secs();
    if cfg.get("fps").is_some() && dt > 0.0 {
        *fps += (1.0 / dt - *fps) * 0.05;
        ui.label("fps", Anchor::BottomLeft, &format!("{:.0} к/с", *fps));
    }
    if h.done && !*told {
        *told = true;
        ui.open(Panel::new("end", "Убрали в холодильник").text(&format!("Хозяйка нарезала вас на пять порций и накрыла тарелкой. До завтра.\n\n{}", bag(&game))).button("again", "Ещё раз").button("authors", "Авторы моделей"));
    }
    if !game.on || game.over || !s.ready {
        return;
    }
    game.left = (game.left - dt).max(0.0);
    game.said -= dt;
    let t = 86400.0 - game.left;
    ui.label("clock", Anchor::Top, &format!("{:02}:{:02}:{:02}", (t / 3600.0) as u32 % 24, (t / 60.0) as u32 % 60, t as u32 % 60));
    let kg = weight(&game);
    ui.label("weight", Anchor::TopLeft, &format!("Холодец: {kg:.1} из {NEED} кг\nВпитано: {}", game.count));
    ui.bar("charge", Anchor::Bottom, "", s.charge);
    if s.charge == 0.0 {
        ui.hide("charge");
    }
    let won = s.at.x > ROOM[0] + 0.4 && s.at.y < 2.0;
    if won || game.eaten_up || game.left == 0.0 {
        game.over = true;
        commands.spawn(SoundFile::interface("chime.wav").volume(0.6));
        let text = format!("{}\n\nВес: {kg:.1} кг. Впитано: {}. Падений с высоты: {}. Укусов: {}. Вляпались: {}.", bag(&game), game.count, game.falls, game.bites, game.stuck);
        ui.open(if won {
            Panel::new("end", "Свобода!").text(&format!("Вы сбежали за {:.0} с до курантов. В коридоре светло, гулко, и пёс остался по ту сторону.\n\n{text}", game.left)).button("again", "Ещё раз").button("authors", "Авторы моделей")
        } else if game.eaten_up {
            Panel::new("end", "Хороший мальчик").text(&format!("Пёс облизывается. От холодца осталась только петрушка.\n\n{text}")).button("again", "Ещё раз").button("authors", "Авторы моделей")
        } else {
            Panel::new("end", "С Новым годом").text(&format!("Бьют куранты. Гости вернулись. Вас подали с хреном.\n\n{text}")).button("again", "Ещё раз").button("authors", "Авторы моделей")
        });
    }
}

#[cfg(target_arch = "wasm32")]
fn restart() {
    page::reload();
}
#[cfg(not(target_arch = "wasm32"))]
fn restart() {}

#[cfg(target_arch = "wasm32")]
mod page {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen(inline_js = "export function reload() { const u = new URL(location.href); u.searchParams.set('play', '1'); location.replace(u); }")]
    extern "C" {
        pub fn reload();
    }
}
