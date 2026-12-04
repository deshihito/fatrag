---
id: m4-shared-kv
title: Shared-KV MQA
parent: architecture
summary: 128 query heads が単一 KV head（256次元）を共有し KV 量を 1/4 に
keywords: [shared KV, MQA, KV head, 256, query heads]
related: [m4-msa2, m4-mflashkv]
source: [src-shared-kv]
---

Shared-KV MQA は、MSA2 の Main Branch における KV（key / value）の持ち方である。
M4 では 128 個の query heads に対して、KV head は 1 本だけ（次元 256）を
全 query heads で共有する。通常の multi-head attention では head ごとに
KV を持つため、KV cache は head 数に比例して大きくなる。共有化はこの量を
直接削る変更であり、M4 では 1 トークンあたりの KV cache が
前世代の MSA と比べて 4 分の 1 になったと報告されている。

効果は 2 つある。第 1 に、同じ HBM 容量でもより長い文脈や
より多くの同時リクエストを扱える。第 2 に、デコード時に読み出す KV の量が
減るため、帯域律速になりやすいデコードの速度が上がる。同社は FP8 での
デコード性能が前世代比で 8 倍、prefill のスループットが 4.48 倍になったと
報告している（いずれも同社測定）。

代償として、KV の表現力は head ごとに KV を持つ場合より制約される。
この制約を品質面で補うのが、ブロック選択の精度（m4-msa2）と
学習時の適応であると考えられる。つまり Shared-KV は単独の圧縮 trick ではなく、
「選択するブロックを絞る」「KV 自体を共有して小さくする」「残りを SSD に逃がす」
という 3 段のメモリ削減の一段として位置付けられる。SSD へ逃がす仕組みは
m4-mflashkv を参照。

なお、1 トークンの KV が 8bit 量子化で 256 バイトになるという数値は、
この 256 次元という設計から直接出てくるもので、MFlashKV のブロックサイズ
（16 トークン × 256 バイト = 4KiB）の前提にもなっている。
