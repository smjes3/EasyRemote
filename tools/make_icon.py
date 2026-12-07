"""生成 EasyRemote 应用图标：两个节点 + 连接弧线。
依赖 Pillow。输出 src-tauri/icons/icon.png 与 icon.ico。
设计：蓝底圆角方块，白色两个节点与一条 S 形连接弧线，呼应"远程连接/会话坞"。
"""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "src-tauri" / "icons"
OUT.mkdir(parents=True, exist_ok=True)

BLUE = (47, 107, 246, 255)   # 与前端 --brand 一致
WHITE = (255, 255, 255, 255)


def draw_icon(size: int) -> Image.Image:
    # 超采样抗锯齿
    ss = 4
    s = size * ss
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    m = int(s * 0.06)
    # 蓝色圆角底
    d.rounded_rectangle([m, m, s - m, s - m], radius=int(s * 0.22), fill=BLUE)
    # 两个节点（左大右小），白色实心
    cy = s * 0.5
    r1, r2 = s * 0.105, s * 0.085
    x1, x2 = s * 0.34, s * 0.66
    # 连接弧线：用多段线画一条向上弯的贝塞尔近似
    pts = []
    for i in range(41):
        t = i / 40
        x = x1 + (x2 - x1) * t
        y = cy - s * 0.15 * (4 * t * (1 - t))  # 抛物线拱起
        pts.append((x, y))
    d.line(pts, fill=WHITE, width=int(s * 0.045), joint="curve")
    # 节点描白边 + 蓝心，形成"连接端点"感
    for (x, r) in [(x1, r1), (x2, r2)]:
        d.ellipse([x - r, cy - r, x + r, cy + r], fill=WHITE)
        d.ellipse([x - r * 0.45, cy - r * 0.45, x + r * 0.45, cy + r * 0.45], fill=BLUE)
    return img.resize((size, size), Image.LANCZOS)


png = draw_icon(512)
png.save(OUT / "icon.png")
png.save(
    OUT / "icon.ico",
    sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
)
print("已生成:", OUT / "icon.png", OUT / "icon.ico")
