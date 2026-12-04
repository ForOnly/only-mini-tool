-- 脚本库重构：清掉早已不读不写的三列；新增运行历史（只记怎么跑的与结果，不存输出正文）
ALTER TABLE scripts DROP COLUMN language;
ALTER TABLE scripts DROP COLUMN interpreter_path;
ALTER TABLE scripts DROP COLUMN args_template_json;

-- 历史行不可变，没有 updated_at
CREATE TABLE IF NOT EXISTS script_runs (
  id           INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
  script_id    INTEGER    NOT NULL,
  started_at   TEXT       NOT NULL,
  duration_ms  INTEGER    NOT NULL,
  status       TEXT       NOT NULL,
  exit_code    INTEGER,
  venv_ref     TEXT,
  command      TEXT       NOT NULL,
  params_json  TEXT       NOT NULL,
  created_at   TEXT       NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_script_runs_script ON script_runs(script_id, id DESC);
