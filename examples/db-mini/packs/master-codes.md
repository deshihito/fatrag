---
id: master-codes
title: コード表（受注ステータス・地域）
parent: master
keywords: [コード表, マスタ, 受注ステータス, 地域, order_status_codes, region_codes]
related: [sales-orders-schema, sales-customers-schema]
source: [master-codes-csv]
summary: 受注ステータスと地域のコード値対応表
classification: internal
updated: 2026-11-15
---

table,code,label,description
order_status_codes,NEW,新規,受注が登録され未処理の状態
order_status_codes,CONFIRMED,確定,受注内容が確定し出荷準備に入れる状態
order_status_codes,SHIPPED,出荷済,倉庫から出荷が完了した状態
order_status_codes,CANCELLED,取消,顧客都合または社内判断で取り消された状態
region_codes,HKD,北海道,北海道全域
region_codes,THK,東北,青森・岩手・宮城・秋田・山形・福島
region_codes,KNT,関東,茨城・栃木・群馬・埼玉・千葉・東京・神奈川
region_codes,KNS,関西,滋賀・京都・大阪・兵庫・奈良・和歌山
region_codes,KYS,九州,福岡・佐賀・長崎・熊本・大分・宮崎・鹿児島
region_codes,CBS,中部,山梨・長野・岐阜・静岡・愛知
region_codes,CUG,中国,鳥取・島根・岡山・広島・山口
region_codes,SKK,四国,徳島・香川・愛媛・高知
region_codes,OKN,沖縄,沖縄県全域
