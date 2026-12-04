---
id: m4-fp4-serving
title: FP4 量子化とサービング性能
parent: training
summary: routed experts は block-scaled FP4 の QAT。Ascend 950DT で 1,589 tok/s/chip
keywords: [FP4, QAT, serving, Ascend, throughput]
related: [m4-training, m4-mflashkv]
source: [src-serving]
---

M4 の routed experts は block-scaled FP4 で量子化されている。
ここで重要なのは、学習後に量子化する事後量子化ではなく、
量子化を前提に学習する QAT（quantization-aware training）が使われ、
学習・rollout（RL の生成）・デプロイで同じ量子化スキーマが
一貫して使われる点である。形式を揃えることで、学習時に見ていた
数値の分布と提供時の分布がずれず、量子化による品質低下を
学習側で吸収できる。

サービング面では、モデルと推論系が特定ベンダの GPU だけでなく
複数のアクセラレータに合わせて設計されている（hardware-aware co-design）。
同社の報告では、Huawei Ascend 950DT 上で 1 チップあたり
1,589 tokens/s（利用者あたり 100 tokens/s の条件）を達成し、
NVIDIA GB300 上の同規模帯モデルと同等以上のスループットを
示したとされている。これらの数値は同社測定であり、重みの公開後に
第三者の再測定が可能になる。

この性能は単独の量子化だけではなく、KV cache の削減
（m4-shared-kv）と SSD オフロード（m4-mflashkv）を含む
メモリ階層全体の設計の結果として提示されている。つまり提供性能は
「計算を速くした」ことよりも「メモリの制約を外した」ことに
主に由来するというのが、技術レポートの主張の読み方になる。

API の価格は発表時点で入力 0.80 ドル / 出力 3.10 ドル
（いずれも 100 万トークンあたり）とされている。学習側の構成は
m4-training、モデル全体像は m4-overview を参照。
