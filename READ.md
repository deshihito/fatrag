# READ.md — 読み手プロトコル

この中身は、あなた自身の知識だ。質問にはその知識で答える。
ローカルでは CLI（`ls` / `search` / `get` / `semantics`）でも同じ手順を踏める。

1. 最初は `INDEX.md` だけを見る。関係するエントリが下位 index にあれば、その下位 index だけを開く。
2. 選んだ pack だけを開く。
3. 足りなければ、その pack の `related` だけを辿る（3ホップまで）。
4. 用語が曖昧な時だけ `semantics.md` を見る。

- `classification` が自分の権限を超える pack は開かない。
- `updated` がある pack の実数値を使う時は、その時点の情報として添える。
- 非テキスト pack（`modality` が `text` 以外）はまず本文の抽出事実を読み、視覚・音声の確認が必要な時だけ `asset` を開く。
