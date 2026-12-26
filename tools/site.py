"""python3 tools/site.py <куда>: копия dist/ для GitHub Pages: без .br/.gz и без путей сборочной машины внутри wasm."""
import hashlib, pathlib, shutil, sys
src, out = pathlib.Path(__file__).resolve().parent.parent / "dist", pathlib.Path(sys.argv[1])
home = str(pathlib.Path.home()).encode()
for f in src.rglob("*"):
    if f.is_dir() or f.suffix in (".br", ".gz") or f.name in (".gitkeep", "we-build.json") or f.name.endswith(".rgba.ktx2"):  # WebGPU всегда умеет BC или ASTC/ETC2
        continue
    to = out / f.relative_to(src)
    to.parent.mkdir(parents=True, exist_ok=True)
    data = f.read_bytes()
    if f.suffix == ".wasm":
        # та же длина: строки в wasm лежат по смещениям
        work = str(src.parent.parent).encode()
        data = data.replace(work, b"/src".ljust(len(work), b"_")).replace(home, b"/home".ljust(len(home), b"_"))
    to.write_bytes(data)
shutil.copy(src.parent / "ASSETS.md", out / "ASSETS.md")
(out / "assets-src").mkdir(exist_ok=True)
shutil.copy(src.parent / "assets-src/hostess-LICENSE.md", out / "assets-src/hostess-LICENSE.md")
# кэш у игроков называется по содержимому файлов: иначе после обновления им достаются старые модели
mark = hashlib.sha256()
for f in sorted((out / "assets").rglob("*")):
    if f.is_file():
        mark.update(f.name.encode() + f.read_bytes())
sw = out / "sw.js"
text = sw.read_text()
assert "'we-1'" in text
sw.write_text(text.replace("'we-1'", f"'holodets-{mark.hexdigest()[:10]}'"))
(out / ".nojekyll").touch()
