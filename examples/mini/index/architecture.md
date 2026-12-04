# INDEX: architecture

- [MFlashKV（KV の SSD オフロード）](../packs/m4-mflashkv.md) — 全履歴は SSD、HBM は index とホットブロックのみ。4KiB ページ整列と 2 層先読み （keywords: MFlashKV, SSD, offload, prefetch, 4KiB, page）
- [層構成と MoE](../packs/m4-moe.md) — 68層（dense 4 + MoE 64）、384 experts から top-4 + shared expert （keywords: MoE, 68 layers, 384 experts, top-4, shared expert, hidden 7168）
- [MSA2（MiniMax Sparse Attention 2）](../packs/m4-msa2.md) — 軽量 Indexer が 16 トークンブロックを選び、2048 トークンだけに exact attention （keywords: MSA2, sparse attention, indexer, 16 tokens, block, 2048）
- [Shared-KV MQA](../packs/m4-shared-kv.md) — 128 query heads が単一 KV head（256次元）を共有し KV 量を 1/4 に （keywords: shared KV, MQA, KV head, 256, query heads）
- [視覚エンコーダとネイティブマルチモーダル](../packs/m4-vision.md) — 631M ViT を事前学習の最初から混合。画像・動画入力に対応 （keywords: ViT, vision, multimodal, image, video, 631M）
