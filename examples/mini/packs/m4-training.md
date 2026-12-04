---
id: m4-training
title: 学習カリキュラムと RL の統合
parent: training
summary: sparse attention のまま 24K→192K→1M。28 ドメイン RL を MOPD で統合
keywords: [training, curriculum, 24K, 1M, RL, MOPD, distillation]
related: [m4-overview, m4-fp4-serving]
source: [src-training]
---

M4 の学習は 3 つの段階的な工夫からなる。第 1 は、sparse attention を
学習の後段で有効化するのではなく、事前学習の最初から MSA2 の形で
学習することである。推論時と学習時で attention の形が一致するため、
後から sparse 化したときに起こる品質の落差を避けられる。

第 2 は文脈長のカリキュラムである。事前学習は 24K トークンの
シーケンスから始まり、中間学習で 192K、次いで 1M へと段階的に伸ばされる。
短い文脈で基礎を固めてから長い文脈へ進むことで、長文脈対応を
最初から全コストで学習するより効率化している。1M 段階では
量子化の形式も切り替えられていると報告されている。

第 3 は RL（強化学習）の統合方法で、scale-out → scale-in と呼ばれる。
まず 28 のドメインに特化した RL モデルを並列に学習させ（scale-out）、
次に multi-teacher on-policy distillation（MOPD）によって
それら専門家の振る舞いを 1 つのモデルへ統合する（scale-in）。
同社の報告では、蒸留を含む RL 全体で事前学習の 21% に相当する
計算量を使っている。ドメインごとに分けて学習する方が各領域の
最適化が進みやすく、統合時に on-policy 蒸留を使うことで
統合先モデル自身の分布に沿った形で知識を移せる、という設計である。

推論時の計算量を調整する仕組みとして、reasoning effort の段階
（low から max までの 5 段階）が公開されている。段階を上げると
出力トークン数が増える代わりに成功率が上がる、という関係が
同社の評価で示されている。量子化と提供形態については
m4-fp4-serving、モデル全体像は m4-overview を参照。
