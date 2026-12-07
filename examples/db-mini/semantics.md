# Semantics — db-mini（ダミー社内DB）

## 用語定義

- 受注: 顧客からの注文1件。`orders` テーブルの1行に対応する（出典: sources/orders.sql）。
- 顧客ランク: 取引実績による顧客の区分。A: 優良 / B: 通常 / C: 新規（出典: sources/customers.sql の列コメント）。
- 論理削除: 行を物理削除せず状態で無効を表す方式。このDBでは受注について論理削除を行わず、取消はステータスで表す（出典: sources/orders.sql の備考）。

## フィールド・単位

- `total_amount`: 円単位、税込。型は DECIMAL(12,2)（出典: sources/orders.sql）。
- `ordered_at` / `updated_at` / `created_at`: タイムスタンプ。タイムゾーンの扱いは未定義（元のDDLに記載なし）。
- コード値の対応は `master-codes` pack（sources/master-codes.csv のベタ貼り）を正とする。

## 分類軸

index の階層は業務ドメインに従う:

- `sales`: 受注・顧客まわりのスキーマと関係
- `master`: コード表・マスタデータ

## 除外記録

- 顧客の連絡先など個人情報の列は、元の設計メモから受け皿作成時に除外した
  （database プロファイルの除外ルール）。除外した列名は sources/customers.sql の
  備考に記録されている。
