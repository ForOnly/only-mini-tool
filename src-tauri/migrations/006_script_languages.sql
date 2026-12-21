-- 脚本库改为「语言定义 + 运行时」：全局 Python 路径与 venv 引用链下线。
-- 内置语言、默认运行时以及旧设置与 venv 绑定的转换是数据转换，在 Rust 侧
-- （migrations::convert_v6），与本段 DDL 同一事务。
CREATE TABLE IF NOT EXISTS languages (
  id                TEXT PRIMARY KEY NOT NULL,
  label             TEXT    NOT NULL,
  built_in          INTEGER NOT NULL DEFAULT 0,
  extension         TEXT    NOT NULL,
  line_endings      TEXT    NOT NULL,
  bom               INTEGER NOT NULL DEFAULT 0,
  prelude           TEXT    NOT NULL DEFAULT '',
  launch            TEXT    NOT NULL,
  default_program   TEXT    NOT NULL DEFAULT '',
  default_args      TEXT    NOT NULL DEFAULT '',
  env_json          TEXT    NOT NULL DEFAULT '{}',
  params_module     TEXT    NOT NULL,
  formatter         TEXT    NOT NULL,
  probe             TEXT    NOT NULL DEFAULT '',
  editor_language   TEXT    NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS runtimes (
  id           INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
  name         TEXT    NOT NULL UNIQUE COLLATE NOCASE,
  language_id  TEXT    NOT NULL REFERENCES languages(id),
  program      TEXT    NOT NULL,
  args_json    TEXT    NOT NULL DEFAULT '[]',
  is_default   INTEGER NOT NULL DEFAULT 0,
  created_at   TEXT    NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_runtimes_language ON runtimes(language_id);
-- 每种语言至多一个默认运行时
CREATE UNIQUE INDEX IF NOT EXISTS idx_runtimes_default
  ON runtimes(language_id) WHERE is_default = 1;

-- 两列的回填在数据转换里完成（SQLite 不允许给带外键的列加非空默认值）
ALTER TABLE scripts ADD COLUMN language_id TEXT REFERENCES languages(id);
ALTER TABLE scripts ADD COLUMN runtime_id INTEGER REFERENCES runtimes(id);
ALTER TABLE script_runs RENAME COLUMN venv_ref TO runtime_ref;

-- 列表的固定、单脚本的超时覆盖与全局快捷键绑定；运行记录带运行 id，输出快照按它落盘
ALTER TABLE scripts ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
ALTER TABLE scripts ADD COLUMN timeout_ms INTEGER;
ALTER TABLE scripts ADD COLUMN hotkey TEXT;
ALTER TABLE script_runs ADD COLUMN run_id TEXT;
