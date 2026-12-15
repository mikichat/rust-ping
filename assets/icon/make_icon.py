# MultiPing 프로그램 아이콘을 Pillow로 1024 px에 그린 뒤 축소해 ICO와 PNG로 저장하는 생성 스크립트.
"""MultiPing 아이콘 생성 스크립트.

실행(저장소 루트에서): python -I assets/icon/make_icon.py
출력: assets/icon/multiping.ico (16, 24, 32, 48, 64, 128, 256 px), assets/icon/multiping.png (256 px)
"""
from pathlib import Path

from PIL import Image, ImageDraw

OUT_DIR = Path(__file__).resolve().parent

S = 1024                       # 원본 캔버스 한 변
MARGIN = 24                    # 바깥 여백
RADIUS = 220                   # 둥근 사각형 모서리 반지름
TOP = (0x15, 0x65, 0xC0)       # #1565C0
BOTTOM = (0x0D, 0x47, 0xA1)    # #0D47A1
WHITE = (255, 255, 255)
GREEN = (0x34, 0xD3, 0x6B)     # 정상 호스트 점
RED = (0xFF, 0x4D, 0x4D)       # 응답 없는 호스트 점
LINE_W = 104                   # 핑 선 굵기 (16 px에서 약 1.7 px)
CAP_R = LINE_W // 2

# 핑 파형: 평평한 구간, 날카로운 위 스파이크, 아래 스파이크, 평평한 구간.
BASE_Y = 460
PULSE = [
    (170, BASE_Y),
    (380, BASE_Y),
    (470, 240),   # 위 스파이크 꼭대기
    (560, 690),   # 아래 스파이크 바닥
    (650, BASE_Y),
    (854, BASE_Y),
]

# 여러 호스트를 뜻하는 상태 점 (아래쪽 가로 줄, 왼쪽부터 초록, 초록, 빨강).
DOT_Y = 820
DOT_R = 56
DOTS = [(342, GREEN), (512, GREEN), (682, RED)]

SIZES = [16, 24, 32, 48, 64, 128, 256]


def render() -> Image.Image:
    """1024 px 원본 아이콘을 RGBA로 그린다."""
    # 세로 그라데이션 배경.
    background = Image.new("RGB", (S, S))
    bg_draw = ImageDraw.Draw(background)
    for y in range(S):
        t = y / (S - 1)
        color = tuple(round(a + (b - a) * t) for a, b in zip(TOP, BOTTOM))
        bg_draw.line([(0, y), (S - 1, y)], fill=color)

    # 둥근 사각형 모양의 알파 마스크.
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [MARGIN, MARGIN, S - 1 - MARGIN, S - 1 - MARGIN], radius=RADIUS, fill=255
    )
    canvas = background.convert("RGBA")
    canvas.putalpha(mask)

    draw = ImageDraw.Draw(canvas)

    # 핑 선: 둥근 꺾임 + 양 끝 둥근 끝점.
    draw.line(PULSE, fill=WHITE, width=LINE_W, joint="curve")
    for x, y in (PULSE[0], PULSE[-1]):
        draw.ellipse([x - CAP_R, y - CAP_R, x + CAP_R, y + CAP_R], fill=WHITE)

    # 상태 점.
    for x, color in DOTS:
        draw.ellipse([x - DOT_R, DOT_Y - DOT_R, x + DOT_R, DOT_Y + DOT_R], fill=color)

    return canvas


def main() -> None:
    base = render()

    png = base.resize((256, 256), Image.Resampling.LANCZOS)
    png.save(OUT_DIR / "multiping.png", format="PNG")

    # Pillow가 1024 px 원본을 각 크기로 LANCZOS 축소해 ICO에 담는다.
    base.save(
        OUT_DIR / "multiping.ico",
        format="ICO",
        sizes=[(s, s) for s in SIZES],
    )


if __name__ == "__main__":
    main()
