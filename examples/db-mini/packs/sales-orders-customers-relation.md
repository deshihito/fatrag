---
id: sales-orders-customers-relation
title: 受注と顧客の関係
parent: sales
keywords: [外部キー, テーブル関係, 結合, orders, customers, customer_id]
related: [sales-orders-schema, sales-customers-schema]
source: [orders-sql, customers-sql]
summary: orders.customer_id から customers への外部キー関係（両テーブルの原文を併記）
classification: internal
updated: 2026-12-01
---

-- 受注テーブル定義（ダミー社内DB、業務システム sales_db）
CREATE TABLE orders (
  order_id      BIGINT PRIMARY KEY,        -- 受注ID（自動採番）
  customer_id   BIGINT NOT NULL,           -- 顧客ID（customers.customer_id への外部キー）
  status_code   VARCHAR(16) NOT NULL,      -- 受注ステータスコード（order_status_codes.code を参照）
  region_code   VARCHAR(8)  NOT NULL,      -- 配送地域コード（region_codes.code を参照）
  total_amount  DECIMAL(12,2) NOT NULL,    -- 合計金額（円、税込）
  ordered_at    TIMESTAMP NOT NULL,        -- 受注日時
  updated_at    TIMESTAMP NOT NULL         -- 最終更新日時
);
-- 備考: 論理削除は行わない。取消は status_code = 'CANCELLED' で表す。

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
