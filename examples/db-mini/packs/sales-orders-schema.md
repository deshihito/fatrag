---
id: sales-orders-schema
title: 受注テーブルの定義
parent: sales
keywords: [受注, テーブル定義, スキーマ, orders, order_id, status_code]
related: [sales-customers-schema, master-codes]
source: [orders-sql]
summary: 受注テーブルの列定義と外部キー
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
