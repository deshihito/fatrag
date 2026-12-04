---
id: m4-msa2
title: MSA2（MiniMax Sparse Attention 2）
parent: architecture
summary: 軽量 Indexer が 16 トークンブロックを選び、2048 トークンだけに exact attention
keywords: [MSA2, sparse attention, indexer, 16 tokens, block, 2048]
related: [m4-shared-kv, m4-mflashkv, m4-moe]
source: [src-msa2]
---

MSA2 は M4 の全 68 層で使われる sparse attention 機構である。
通常の attention は各トークンが過去の全トークンと比較するため、
文脈が 100 万トークンになると計算量とメモリが破綻する。MSA2 はこれを
2 つの分岐に分けることで避ける。

第 1 の分岐は軽量な Index Branch（Indexer）である。文脈を 16 トークン単位の
ブロックに切り、各ブロックの重要度を安い計算でスコア付けする。
第 2 の分岐は Main Branch で、Indexer が選んだブロックに対してだけ、
正確な softmax attention を計算する。M4 の設定では 128 ブロックが選ばれるため、
1 トークンあたりの attention 予算は 16 × 128 = 2,048 トークンに固定される。
文脈全体が 10 万トークンでも 100 万トークンでも、この予算は変わらない。

前世代の MSA との違いはブロックの粒度である。MSA のブロックは 128 トークンで、
MSA2 はその 8 分の 1 の 16 トークンにした。粒度を細かくすると、
文脈の中に散らばった関連箇所をより正確に拾えるようになる一方、
Indexer が扱うブロック数は増える。予算（2,048 トークン）を保ったまま
粒度だけを細かくした点が、MSA から MSA2 への中心的な変更である。

Indexer は近似でブロックを選ぶが、選ばれたブロックに対する attention 自体は
近似ではなく通常の計算である。そのため品質は Indexer の選択精度
（本当に必要なブロックを上位に含められるか）に依存する。
この「軽い選択 → 重い正確計算」という分離は、検索やデータベース参照など
attention 以外の処理にも転用できる一般的な型である。

KV の量を減らす仕組みは m4-shared-kv で扱う。また Indexer の選択結果は
2 層先の分まで早めに確定し、それが SSD からの先読み（m4-mflashkv）を可能にする。
