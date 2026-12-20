"""確定の遅延を集計する（tasks.md T069、SC-002）。

詳細ログ（設定の log.debug = true）の `Timing { lateness: ..., processing: ... }` を読み、
遅延 = 期限からの遅れ + 処理時間（マイクロ秒）の分布を出す。判定は打鍵がそろった時点か期限の時刻で確定するので、
これが確定してから送り終えるまでの遅延になる。

使い方:
    python scripts/latency.py [ログファイル ...]

ログファイルを省くと、%LOCALAPPDATA%\\Morote\\logs\\ の全ファイルを読む。
99 パーセンタイルが 5 ms 以内なら終了コード 0、超えれば 1、記録がなければ 2 で終わる。
"""

from __future__ import annotations

import glob
import math
import os
import re
import sys

LIMIT_US = 5000
TIMING = re.compile(r"Timing \{ lateness: (None|Some\((\d+)\)), processing: (\d+) \}")


def percentile(sorted_values: list[int], p: float) -> int:
    """最近傍法のパーセンタイル。"""
    rank = math.ceil(p / 100 * len(sorted_values))
    return sorted_values[max(0, min(len(sorted_values), rank) - 1)]


def summary(name: str, values: list[int]) -> str:
    if not values:
        return f"{name}: 記録なし"
    v = sorted(values)
    return (
        f"{name}: {len(v)} 件, 中央値 {percentile(v, 50)} us, "
        f"99% {percentile(v, 99)} us, 最大 {v[-1]} us"
    )


def main(paths: list[str]) -> int:
    if not paths:
        local = os.environ.get("LOCALAPPDATA", "")
        paths = sorted(glob.glob(os.path.join(local, "Morote", "logs", "morote.*.log")))
    on_key: list[int] = []
    on_deadline: list[int] = []
    for path in paths:
        with open(path, encoding="utf-8", errors="replace") as f:
            for line in f:
                m = TIMING.search(line)
                if not m:
                    continue
                processing = int(m.group(3))
                if m.group(2) is None:
                    on_key.append(processing)
                else:
                    on_deadline.append(int(m.group(2)) + processing)
    both = on_key + on_deadline
    print(f"読んだファイル: {len(paths)}")
    print(summary("キーの受信で確定", on_key))
    print(summary("期限で確定", on_deadline))
    print(summary("全体", both))
    if not both:
        print("Timing の記録がありません。設定で log.debug = true にして入力してください")
        return 2
    p99 = percentile(sorted(both), 99)
    ok = p99 <= LIMIT_US
    print(f"SC-002（99% が {LIMIT_US} us 以内）: {'満たす' if ok else '満たさない'}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
