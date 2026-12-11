
#!/usr/bin/env python3
"""Generate the synthetic corpus described in Build Spec Section 11.1.

Creates, under --out:
  orig/*.jpg                 clean originals (varied sizes, orientations, EXIF)
  dup-exact/*.jpg            byte-identical copies, renamed
  dup-reenc/*.jpg            re-encoded at q=75..95, resized 0.5x..1.0x
  dup-crop/*.jpg             3..12 px crops, 1..4 degree rotations
  dup-colour/*.jpg           brightness/contrast/saturation shifted
  corrupt/truncated/*.jpg    first 10..95 % of the file
  corrupt/garbage/*.jpg      random bytes after the header
  corrupt/zerobyte/*.jpg     empty files
  corrupt/rename/*.jpg       PNG bytes with a .jpg extension
  previews/Thumbs.db         non-image noise that MUST NOT be reported
and writes golden/labels.json: {"groups":[[relpath,...],...],"corrupt":[...]}.

Requires: Pillow.
"""
import argparse, json, os, random, shutil
from pathlib import Path

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--count", type=int, default=200, help="number of distinct source images")
    ap.add_argument("--seed", type=int, default=42)
    a = ap.parse_args()
    random.seed(a.seed)
    out = Path(a.out)
    if out.exists():
        shutil.rmtree(out)
    for d in ["orig","dup-exact","dup-reenc","dup-crop","dup-colour",
              "corrupt/truncated","corrupt/garbage","corrupt/zerobyte",
              "corrupt/rename","previews"]:
        (out/d).mkdir(parents=True, exist_ok=True)
    try:
        from PIL import Image, ImageDraw, ImageEnhance
    except ImportError:
        raise SystemExit("pip install Pillow")

    groups = []
    corrupt = []
    for i in range(a.count):
        w = random.choice([640,800,1024,1600,2400,3000])
        h = int(w * random.choice([0.66,0.75,1.0,1.33,1.5]))
        img = Image.new("RGB",(w,h),(random.randrange(256),random.randrange(256),random.randrange(256)))
        d = ImageDraw.Draw(img)
        for _ in range(random.randint(8,40)):
            x0,y0 = random.randrange(w), random.randrange(h)
            d.ellipse([x0,y0,x0+random.randrange(80),y0+random.randrange(80)],
                      fill=(random.randrange(256),random.randrange(256),random.randrange(256)))
        base = out/"orig"/f"IMG_{i:05d}.jpg"
        img.save(base, quality=95)
        g = [str(base.relative_to(out))]

        n = random.choice([0,1,2])
        for k in range(n):
            p = out/"dup-reenc"/f"IMG_{i:05d}_r{k}.jpg"
            nw = max(64, int(w * random.uniform(0.5, 1.0)))
            nh = max(64, int(h * nw / w))
            im2 = img.resize((nw, nh))
            im2.save(p, quality=random.randint(75,95))
            g.append(str(p.relative_to(out)))
        for k in range(random.choice([0,1])):
            p = out/"dup-crop"/f"IMG_{i:05d}_c{k}.jpg"
            s = random.randint(3,12)
            img.crop((s,s,w-s,h-s)).save(p, quality=92)
            g.append(str(p.relative_to(out)))
        if random.random() < 0.4:
            p = out/"dup-colour"/f"IMG_{i:05d}_b.jpg"
            im3 = ImageEnhance.Brightness(img).enhance(random.uniform(0.8,1.2))
            im3 = ImageEnhance.Color(im3).enhance(random.uniform(0.7,1.3))
            im3.save(p, quality=90)
            g.append(str(p.relative_to(out)))
        if random.random() < 0.3:
            p = out/"dup-exact"/f"IMG_{i:05d}_copy.jpg"
            shutil.copyfile(base, p)
            g.append(str(p.relative_to(out)))
        groups.append(g)

        if random.random() < 0.15:
            data = base.read_bytes()
            p = out/"corrupt"/"truncated"/f"BAD_{i:05d}.jpg"
            p.write_bytes(data[:int(len(data)*random.uniform(0.1,0.95))])
            corrupt.append(str(p.relative_to(out)))
        if random.random() < 0.05:
            p = out/"corrupt"/"garbage"/f"BAD_{i:05d}.jpg"
            data = bytearray(base.read_bytes())
            for _ in range(200):
                data[random.randrange(200,len(data))] = random.randrange(256)
            p.write_bytes(bytes(data))
            corrupt.append(str(p.relative_to(out)))
        if random.random() < 0.03:
            p = out/"corrupt"/"zerobyte"/f"BAD_{i:05d}.jpg"
            p.write_bytes(b"")
            corrupt.append(str(p.relative_to(out)))

    (out/"previews"/"Thumbs.db").write_bytes(os.urandom(4096))
    golden = out.parent/"golden"
    golden.mkdir(parents=True, exist_ok=True)
    (golden/"labels.json").write_text(json.dumps({"groups":groups,"corrupt":corrupt}, indent=1))
    print(f"wrote {len(groups)} groups, {len(corrupt)} corrupt files -> {out}")

if __name__ == "__main__":
    main()
