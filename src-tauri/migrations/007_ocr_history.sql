-- OCR 识别历史：识别完成的记录，原图另存应用数据目录；失败与取消的不入库。行不可变，没有 updated_at
CREATE TABLE IF NOT EXISTS ocr_history (
  id           INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
  created_at   TEXT       NOT NULL DEFAULT (datetime('now')),
  source       TEXT       NOT NULL,
  engine       TEXT       NOT NULL,
  image_file   TEXT       NOT NULL,
  width        INTEGER    NOT NULL,
  height       INTEGER    NOT NULL,
  text         TEXT       NOT NULL DEFAULT '',
  words_json   TEXT       NOT NULL DEFAULT '[]',
  duration_ms  INTEGER
);

CREATE INDEX IF NOT EXISTS idx_ocr_history_created ON ocr_history(created_at DESC);
