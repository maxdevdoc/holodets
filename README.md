# Холодец сбежал

Вы холодец на новогоднем столе. Впитывайте всё подряд, наберите вес, выдавите тугую дверь и уползите из кухни до боя курантов.

Прототип: одна кухня. Играть: https://maxdevdoc.github.io/holodets/ (нужен браузер с WebGPU: свежий Chrome, Edge или Safari 26)

Сделано на [we-engine](https://github.com/maxdevdoc/we-engine). Движок должен лежать рядом, в `../web-engine`, на коммите `3dbb99e` или новее.

```sh
sh tools/gen-assets.sh                       # звуки
../web-engine/target/debug/we build web      # сборка в dist/
../web-engine/target/debug/we serve --port 4410
```

Управление: WASD или стик ползти, мышь смотреть, пробел удерживать и отпустить прыгнуть, Esc пауза.

- `src/jelly.rs` тело: ползание, прыжок, рост, глаза, камера
- `src/kitchen.rs` кухня и всё, что на столе
- `src/play.rs` правила: впитывание, дверь, куранты, меню, звук
- `src/pilot.rs` автопилот: `?pilot=1` проходит кухню сам, так проверяется, что сбежать можно
- `tools/site.py` копия сборки для сайта
