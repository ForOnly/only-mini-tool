-- 运行时健康：最近一次「测试」或真实运行的时间与结果；从没跑过三列都为空。
-- 改程序或前缀参数时后端会把三列清空，上次的检查结果不再作数。
ALTER TABLE runtimes ADD COLUMN last_check_at TEXT;
ALTER TABLE runtimes ADD COLUMN last_check_ok INTEGER;
ALTER TABLE runtimes ADD COLUMN last_check_detail TEXT;
