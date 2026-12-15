"""Original parametric furniture. Run from repo root with mitsuba 3.9 and numpy."""

import csv, math, sys
from pathlib import Path
import numpy as np
import mitsuba as mi

mi.set_variant("scalar_rgb")
T = mi.ScalarTransform4f
dest = Path("apps/shopify/public/catalog")
rows = list(csv.reader(open("data/catalog.csv", encoding="utf-8-sig"), delimiter=";"))[
    1:
]


def rgb(s):
    v = [(int(s[i : i + 2], 16) / 255) ** 2.2 for i in (0, 2, 4)]
    return dict(type="rgb", value=v)


colors = dict(
    zip(
        "Schwarz Graphit Salbei Creme Kiefer Leinenweiß Moos Messing Nussbaum Chrom Oliv Rost Cognac Grau Sand Opalglas Travertin Esche Taupe Bernstein Beige Stahl Keramik".split(),
        "292924 45433f 929d85 ede3cd d5ad7f f0eedf 616a47 c9aa69 885737 969797 81805a a75435 af6238 878480 c7b7a2 fffaed d5bfa6 d8b78f 998474 c9813e cab59b 757675 cdbda6".split(),
    )
)
oak = ["c79c70", "a97752", "664533", "be976c", "856245", "995934"]
cloth = ["e7e1d3", "cbbba4", "888078", "ded3bf", "d6cebe", "b56847"]
wall = ["d8cbb7", "cab79c", "8b9696", "dbd2c2", "c8c0b9", "c49874"]


def add(shape, tx, c, **params):
    scene[str(len(scene))] = dict(
        type=shape,
        to_world=base @ tx,
        bsdf=dict(type="diffuse", reflectance=rgb(c)),
        **params,
    )


def box(x, y, z, w, d, h, c, r=0):
    # A bevelled cuboid mesh with smooth vertex normals.
    if not r:
        add("cube", T().translate([x, y, z]).scale([w / 2, d / 2, h / 2]), c)
        return
    half = np.array([w, d, h]) / 2
    r = min(r, half.min() * 0.98)
    inner = half - r
    vertices = []
    normals = []
    faces = []
    for axis in range(3):
        for sign in (-1, 1):
            start = len(vertices)
            for a in range(6):
                for b in range(6):
                    i, j, k = axis, (axis + 1) % 3, (axis + 2) % 3
                    p = np.zeros(3)
                    p[i] = half[i] * sign
                    for ax, t in ((j, a), (k, b)):
                        p[ax] = (-1 if t < 3 else 1) * (
                            inner[ax] + r * [1, 0.42, 0, 0, 0.42, 1][t]
                        )
                    q = np.clip(p, -inner, inner)
                    n = p - q
                    n /= np.linalg.norm(n)
                    vertices.append(q + r * n + [x, y, z])
                    normals.append(n)
                    if a * b:
                        m = start + a * 6 + b
                        for tri in ((m - 7, m - 1, m), (m - 7, m, m - 6)):
                            faces.append(tri[::sign])
    mat = mi.load_dict(dict(type="diffuse", reflectance=rgb(c)))
    props = mi.Properties()
    props["bsdf"] = mat
    mesh = mi.Mesh("soft", len(vertices), len(faces), props, has_vertex_normals=True)
    data = mi.traverse(mesh)
    transform = np.asarray(base.matrix)
    data["vertex_positions"] = (
        (np.array(vertices) @ transform[:3, :3].T + transform[:3, 3])
        .astype("f")
        .ravel()
    )
    data["vertex_normals"] = (
        (np.array(normals) @ transform[:3, :3].T).astype("f").ravel()
    )
    data["faces"] = np.asarray(faces, dtype="uint32").ravel()
    data.update()
    scene[str(len(scene))] = mesh


def rod(p, q, r, c):
    add("cylinder", T(), c, p0=p, p1=q, radius=r)


def disk(x, y, z, r, h, c):
    rod([x, y, z - h / 2], [x, y, z + h / 2], r, c)
    add("disk", T().translate([x, y, z + h / 2]).scale(r), c)
    add("disk", T().translate([x, y, z - h / 2]).rotate([1, 0, 0], 180).scale(r), c)


def ball(x, y, z, w, d, h, c):
    a, b = np.meshgrid(
        np.linspace(0.0005, np.pi - 0.0005, 24), np.linspace(0, 2 * np.pi, 41)
    )
    v = np.stack(
        [np.sin(a) * np.cos(b), np.sin(a) * np.sin(b), np.cos(a)], axis=-1
    ).reshape(-1, 3)
    mat = mi.Properties()
    mat["bsdf"] = mi.load_dict(dict(type="diffuse", reflectance=rgb(c)))
    faces = [
        tri
        for i in range(40)
        for j in range(23)
        for k in [i * 24 + j]
        for tri in [(k, k + 1, k + 24), (k + 1, k + 25, k + 24)]
    ]
    mesh = mi.Mesh("oval", len(v), len(faces), mat, has_vertex_normals=True)
    data = mi.traverse(mesh)
    m = np.asarray(base.matrix)
    data["vertex_positions"] = (
        ((v * [w, d, h] + [x, y, z]) @ m[:3, :3].T + m[:3, 3]).astype("f").ravel()
    )
    norm = v / [w, d, h]
    norm /= np.linalg.norm(norm, axis=1)[:, None]
    data["vertex_normals"] = (norm @ m[:3, :3].T).astype("f").ravel()
    data["faces"] = np.asarray(faces, dtype="uint32").ravel()
    data.update()
    scene[str(len(scene))] = mesh


def furniture(idx, x=0, y=0, angle=0, alt=False):
    global base
    base = T().translate([x, y, 0]).rotate([0, 0, 1], angle)
    n = idx // 6
    s = idx % 6
    row = rows[idx]
    w = int(row[8]) / 100
    c = colors.get(row[10 if alt else 9], cloth[s] if n in [0, 1, 8, 11] else oak[s])
    wood = "292724" if alt else oak[s]
    dark = "332c28"
    accent = ["917853", "85715d", "222422", "bc9a71", "59534e", "a34b29"][s]

    def legs(a, b, h, r=0.025, t=0):
        for i in (-1, 1):
            for j in (-1, 1):
                rod((i * (a + t), j * (b + t), 0), (i * a, j * b, h), r, wood)

    if n in [0, 1]:
        legs(w / 2 - 0.13, 0.31, 0.22, 0.036, 0.03)
        box(0, 0, 0.245, w, 0.88, 0.25, c, 0.087)
        for i in [-1, 1]:
            box(i * (w / 2 - 0.10), 0, 0.46, 0.20, 0.88, 0.53, c, 0.09)
        count = 1 if n else (2 if s % 2 == 0 else 3)
        size = (w - 0.38) / count
        for j in range(count):
            u = (j - (count - 1) / 2) * size
            box(u, -0.10, 0.425, size - 0.01, 0.67, 0.185, c, 0.076)
            box(u, 0.29, 0.635, size - 0.012, 0.245, 0.56, c, 0.115)
        if not n:
            box(-w / 2 + 0.39, 0.08, 0.635, 0.38, 0.175, 0.365, accent, 0.085)
    elif n in [2, 4, 10]:
        h = 0.4 if n == 2 else 0.75
        depth = [0.62, 0.92, 0.72][[2, 4, 10].index(n)]
        if s in [1, 4] and n != 10:
            for i in [-1, 1]:
                disk(i * w * 0.26, 0, h / 2, 0.136, h, wood)
        else:
            legs(w * 0.41, depth * 0.37, h, 0.037 if n != 4 else 0.055, 0.045)
        box(0, 0, h, w, depth, 0.07, c, 0.027)
        if n == 10:
            box(w * 0.24, 0, 0.64, w * 0.38, 0.59, 0.19, wood, 0.01)
    elif n in (3, 7):
        height = w if n == 3 else 2.03
        if n == 3:
            disk(0, 0, 0.025, 0.165, 0.05, dark)
            rod([0, 0, 0], [0, 0, height - 0.09], 0.014, accent)
        else:
            rod([0, 0, height], [0, 0, 3.0], 0.006, dark)
        r = 0.218 if n == 3 else w / 2
        if s in (0, 1, 5):
            ball(0, 0, height - 0.12, r, r, r * 0.75, c)
        else:
            disk(0, 0, height - 0.115, r, 0.23, c)
        disk(0, 0, height + 0.025, 0.046, 0.09, accent)
        disk(0, 0, height - 0.218, 0.084, 0.025, "faf2d1")
    elif n in (5, 11):
        if n == 11:
            disk(0, 0, 0.07, 0.29, 0.028, dark)
            disk(0, 0, 0.24, 0.046, 0.34, dark)
        else:
            legs(w * 0.37, 0.174, 0.445, 0.024, 0.043)
        box(0, 0, 0.46, w, 0.465, 0.079, c, 0.037)
        for i in [-1, 1]:
            rod((i * w * 0.38, 0.179, 0.415), (i * w * 0.39, 0.236, 0.84), 0.023, wood)
            if s % 2 or n == 11:
                rod(
                    (i * w * 0.46, -0.13, 0.46),
                    (i * w * 0.46, -0.13, 0.663),
                    0.016,
                    wood,
                )
                box(i * w * 0.46, 0.035, 0.67, 0.048, 0.36, 0.04, wood, 0.018)
        if s == 3 and n != 11:
            for k in range(-2, 3):
                rod([k * 0.065, 0.2, 0.48], [k * 0.065, 0.23, 0.84], 0.012, wood)
        box(0, 0.239, 0.785, w + 0.014, 0.068, 0.18 if n == 5 else 0.39, c, 0.032)
    elif n in (6, 9):
        h = 0.78 if n == 6 else 0.54
        count = 4 if n == 6 else 1
        legs(w / 2 - 0.065, 0.166, 0.18, 0.025)
        box(0, 0, h / 2 + 0.08, w, 0.46, h - 0.15, wood, 0.015)
        for j in range(count):
            u = -w / 2 + w / count * (j + 0.5)
            box(u, -0.237, h / 2 + 0.08, w / count - 0.009, 0.025, h - 0.18, c, 0.007)
            ball(u, -0.26, h - 0.12, 0.014, 0.014, 0.014, dark)
    else:
        legs(w / 2 - 0.13, 0.8, 0.2, 0.05)
        box(0, 0, 0.24, w, 2.1, 0.29, c, 0.06)
        box(0, 1, 0.62, w, 0.15, 1.05, c, 0.07)
        box(0, -0.05, 0.44, w - 0.03, 2, 0.232, "f1ebdf", 0.095)
        box(0, -0.42, 0.58, w + 0.06, 1.28, 0.157, cloth[s], 0.076)
        for a in [-1, 1]:
            box(a * w * 0.24, 0.61, 0.596, w * 0.44, 0.415, 0.16, "fffaef", 0.079)
    base = T()


def render(key):
    global scene, base
    isroom = key[0] == "R"
    idx = int(key[1:4]) - 1
    style = idx % 6
    group = idx // 6
    base = T()
    scene = {
        "type": "scene",
        "integrator": {"type": "path", "max_depth": 5},
        "sky": {"type": "constant", "radiance": {"type": "rgb", "value": 0.48}},
    }
    if isroom:
        box(0, 0, -0.05, 16, 14, 0.1, "af9070")
        for k in range(-22, 23):
            box(
                k * 0.244,
                0,
                -0.005,
                0.242,
                10,
                0.014,
                ["c2aa8b", "c1a587", "c8ae8c"][k % 3],
            )
        box(0, 2.34, 1.8, 14, 0.12, 4, wall[style])
        box(4, 0, 1.8, 0.12, 8, 4, wall[style])
        for k in range(11):
            box(2.48 + k * 0.117, 2.21, 1.73, 0.087, 0.11, 3.46, oak[style], 0.012)
        box(0, 2.218, 0.06, 8, 0.084, 0.12, cloth[style])
        box(-0.12, -0.1, 0.012, 3.74, 2.56, 0.018, "d9cdb7", 0.009)
        for j in [-1, 1]:
            box(j * 0.645, 2.2, 1.7, 1.135, 0.045, 1.4, "45372e")
            box(j * 0.645, 2.167, 1.7, 1.095, 0.032, 1.36, "f3e8d2")
            box(
                j * 0.645,
                2.139,
                1.56,
                0.79,
                0.016,
                0.71,
                ["937459", "a3835a", "87785f", "a26541", "bc8d77", "604933"][style],
            )
            disk0 = (
                T()
                .translate([j * 0.645, 2.117, 1.91])
                .rotate([1, 0, 0], 90)
                .scale(0.395)
            )
            add("disk", disk0, "4f5142" if j == 1 else "c08352")
        if group == 1:
            furniture(24 + style, 0, 0)
            for a in (-1, 1):
                for b in (-1, 1):
                    furniture(30 + style, a * 0.54, b * 0.635, 180 if b < 0 else 0)
            furniture(36 + style, 1.65, 1.93)
            furniture(42 + style, 0, 0)
            z = 0.8
        elif group == 0:
            furniture(style, -0.28, 1.19)
            furniture(6 + style, 1.48, -0.29, -54)
            furniture(12 + style, 0, -0.17)
            furniture(18 + style, -1.77, 0.94)
            z = 0.45
        else:
            furniture(48 + style, -0.52, 0.83)
            furniture(54 + style, -1.96, 1.52)
            furniture(60 + style, 1.61, 1.67)
            furniture(66 + style, 1.73, 1.04, 156)
            z = 0.79
        vx, vy = (1.61, 1.74) if group == 2 else (-0.18, -0.17 if group == 0 else 0.03)
        disk(vx + 0.32, vy, z + 0.027, 0.19, 0.05, "62412a")
        ball(vx, vy, z + 0.115, 0.102, 0.102, 0.143, "e8e2d2")
        disk(vx, vy, z + 0.23, 0.045, 0.12, "ded6bf")
        for j in range(-2, 3):
            rod(
                [vx, vy, z + 0.24],
                [vx + j * 0.105, vy, z + 0.56 - 0.016 * j * j],
                0.004,
                "645636",
            )
            ball(
                vx + j * 0.105,
                vy,
                z + 0.56 - 0.016 * j * j,
                0.052,
                0.022,
                0.081,
                "697251",
            )
        for i in range(7):
            x = -2.56 + math.cos(i * 3) * 0.33
            y = 1.6 + math.sin(i * 3) * 0.3
            h = 1.13 + 0.14 * i
            rod([-2.56, 1.6, 0.33], [x, y, h], 0.012, "55452c")
            ball(x, y, h, 0.195, 0.134, 0.41, "646b43")
        disk(-2.56, 1.6, 0.23, 0.23, 0.46, "7d503a")
        eye = [-0.72, -5.55, 1.63]
        target = [0, 0.18, 1.05]
        width, height = 1450, 900
        fov = 54
    else:
        n = idx // 6
        furniture(idx, alt=key.endswith("b"))
        box(0, 0, -0.036, 100, 100, 0.07, "eeece7")
        z = [0.44, 0.45, 0.24, 0.75, 0.39, 0.45, 0.39, 2.25, 0.5, 0.28, 0.4, 0.46][n]
        dist = [3.75, 2.2, 2.4, 3.15, 3.75, 1.72, 3.05, 1.98, 4.7, 1.63, 2.95, 1.93][n]
        target = [0, 0, z]
        eye = [dist * 0.47, -dist * 0.83, z + dist * 0.408]
        width, height = 720, 775
        fov = 40
    scene["light"] = dict(
        type="rectangle",
        to_world=T()
        .look_at(origin=[-3.9, -1.45, 3.95], target=[0, 0, 0.3], up=[0, 0, 1])
        .scale([1.7, 1.45, 1]),
        emitter=dict(
            type="area", radiance=dict(type="rgb", value=10 if isroom else 6.3)
        ),
    )
    scene["camera"] = dict(
        type="perspective",
        fov=fov,
        to_world=T().look_at(origin=eye, target=target, up=[0, 0, 1]),
        film=dict(type="hdrfilm", width=width, height=height),
        sampler=dict(type="independent", sample_count=52 if isroom else 20),
    )
    result = mi.render(mi.load_dict(scene))
    mi.util.write_bitmap(str(dest / (key + ".jpg")), result, write_async=False)
    print(key, flush=True)


keys = sys.argv[1:] or [f"R{i:02}" for i in range(1, 19)] + [
    row[11] + s for row in rows for s in (["", "b"] if row[10] else [""])
]
for key in keys:
    if not (dest / (key + ".jpg")).exists():
        render(key)
