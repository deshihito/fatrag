---
id: sales-customers-schema
title: 顧客テーブルの定義
parent: sales
keywords: [顧客, テーブル定義, スキーマ, customers, customer_id, rank_code]
related: [sales-orders-schema, master-codes]
source: [customers-sql]
summary: 顧客テーブルの列定義
classification: internal
updated: 2026-12-01
---

-- 顧客テーブル定義（ダミー社内DB、業務システム sales_db）
CREATE TABLE customers (
  customer_id   BIGINT PRIMARY KEY,        -- 顧客ID（自動採番）
  customer_name VARCHAR(128) NOT NULL,     -- 顧客名（法人名または個人名）
  region_code   VARCHAR(8)  NOT NULL,      -- 所在地の地域コード（region_codes.code を参照）
  rank_code     VARCHAR(8)  NOT NULL,      -- 顧客ランクコード（A: 優良 / B: 通常 / C: 新規）
  created_at    TIMESTAMP NOT NULL,        -- 登録日時
  updated_at    TIMESTAMP NOT NULL         -- 最終更新日時
);
-- 備考: 個人情報の列（氏名以外の連絡先等）はこの受け皿には含めない（database プロファイルの除外ルール）。
