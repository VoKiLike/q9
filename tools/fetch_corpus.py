# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Скачивает русские литературные тексты с ilibrary.ru в data/corpus/*.txt (UTF-8, простой текст).
Использование: python tools/fetch_corpus.py --out data/corpus --books 4 --max-pages 30
"""

from __future__ import annotations

import argparse
import html as html_mod
import re
import sys
import time
import urllib.request
from pathlib import Path

BASE = "https://ilibrary.ru"
AUTHORS = [
    "dostoevski", "tolstoy", "chekhov", "turgenev", "gogol", "lermontov", "pushkin",
    "kuprin", "bunin", "leskov", "saltykov", "goncharov", "bulgakov", "zoshchenko",
]


def get(url: str) -> str:
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64)"})
    data = urllib.request.urlopen(req, timeout=25).read()
    for enc in ("utf-8", "cp1251"):
        try:
            return data.decode(enc)
        except UnicodeDecodeError:
            continue
    return data.decode("cp1251", "replace")


def strip_html(html: str) -> list[str]:
    i = html.find('<div id="text"')
    if i >= 0:
        j = html.find('<div class="nav', i + 10)
        k = html.find('<!--', i + 10)
        ends = [x for x in (j, k) if x > 0]
        body = html[i : (min(ends) if ends else i + 400_000)]
    else:
        body = html
    body = re.sub(r"<script.*?</script>|<style.*?</style>", " ", body, flags=re.S)
    body = re.sub(r"<br\s*/?>|</p>|</div>|</h\d>", "\n", body, flags=re.I)
    body = re.sub(r"<[^>]+>", " ", body)
    body = html_mod.unescape(body)
    lines = []
    for raw in body.splitlines():
        line = re.sub(r"[ \t\u00a0]+", " ", raw).strip()
        if len(line) >= 30 and re.search(r"[А-Яа-яЁё]", line):
            lines.append(line)
    return lines


def book_pages(html: str, url: str) -> list[str]:
    base = url.rsplit("/p.", 1)[0]
    nums = [int(n) for n in re.findall(rf'href="{re.escape(base)}/p\.(\d+)/index\.html"', html)]
    if not nums:
        return [url]
    return [f"{base}/p.{n}/index.html" for n in range(1, max(nums) + 1)]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, default=Path("data/corpus"))
    ap.add_argument("--books", type=int, default=4)
    ap.add_argument("--max-pages", type=int, default=30)
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    picked: list[tuple[str, str]] = []
    seen: set[str] = set()
    for author in AUTHORS:
        try:
            h = get(f"{BASE}/author/{author}/index.html")
        except Exception as e:  # noqa: BLE001
            print(f"автор {author}: {e}")
            continue
        for href, _tid, title in re.findall(r'href="(/text/(\d+)/p\.1/index\.html)"[^>]*>([^<]{3,80})<', h):
            if href in seen:
                continue
            seen.add(href)
            picked.append((href, title.strip()))
    print(f"найдено книг: {len(picked)}")
    done = 0
    for href, title in picked:
        if done >= args.books:
            break
        if any(p.name.startswith(re.sub(r"[^\wА-Яа-яЁё -]+", "", title).strip().replace(" ", "_")[:30]) for p in args.out.glob("*.txt")):
            continue
        url = BASE + href
        try:
            first = get(url)
            pages = book_pages(first, url)[: args.max_pages]
            lines: list[str] = []
            for i, p in enumerate(pages):
                lines.extend(strip_html(first if i == 0 else get(p)))
                time.sleep(0.15)
            chars = sum(map(len, lines))
            if chars < 40_000:
                print(f"пропуск «{title}»: мало текста ({chars} символов)")
                continue
            safe = re.sub(r"[^\wА-Яа-яЁё -]+", "", title).strip().replace(" ", "_")[:50] or href.strip("/").replace("/", "_")
            path = args.out / f"{safe}.txt"
            path.write_text("\n".join(lines), encoding="utf-8")
            print(f"сохранено: {path.name} — {len(pages)} стр., {chars // 1024} КБ")
            done += 1
        except Exception as e:  # noqa: BLE001
            print(f"ошибка «{title}»: {type(e).__name__}: {e}")
    print("готово" if done else "ничего не скачано")


if __name__ == "__main__":
    main()
