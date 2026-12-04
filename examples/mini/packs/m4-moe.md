---
id: m4-moe
title: 層構成と MoE
parent: architecture
summary: 68層（dense 4 + MoE 64）、384 experts から top-4 + shared expert
keywords: [MoE, 68 layers, 384 experts, top-4, shared expert, hidden 7168]
related: [m4-overview, m4-msa2]
source: [src-moe]
---

MiniMax M4 のトランスフォーマは 68 層で、hidden size は 7,168 である。
層の種類は一様ではなく、最初の 4 層は通常の dense 層（全パラメータを使う層）で、
残りの 64 層が MoE（Mixture of Experts）層になっている。序盤を dense にする構成は、
入力直後の表現形成を全パラメータで安定して行い、その後の層で専門化した
expert に振り分けるという役割分担として読める。

各 MoE 層は 384 個の routed experts を持ち、ルータがテキストトークンごとに
その中から 4 つを選んで活性化する（top-4 routing）。これに加えて、
全トークンで常時活性化する shared expert が 1 つある。shared expert は
トークンによらない共通処理を担い、routed experts はトークンごとの専門処理を担う、
という分担が意図されている。1 トークンあたりの active parameters が
総パラメータ 2.74T に対して 66B に抑えられているのは、この選択的活性化のためである。

画像・動画トークンの扱いはテキストトークンとは一部異なることが報告されているが、
この要約の範囲では詳細は扱わない。視覚入力の変換については m4-vision を参照。

MoE 構造そのものは近年の大規模モデルで一般的な手法であり、M4 の新規性は
expert の数や選択方式よりも、attention とメモリ配置の設計にある。
attention 側の構造は m4-msa2 と m4-shared-kv、KV cache の配置は
m4-mflashkv に分けられている。expert の重みの量子化（FP4）については
m4-fp4-serving で扱う。
