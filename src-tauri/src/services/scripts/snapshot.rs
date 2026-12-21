//! 运行输出快照：一次运行的 stdout / stderr 连同截断信息存成一个 JSON 文件，
//! 目录按运行 id 命名。历史记录只是指向它——文件在，才算有输出可看。

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::domain::{OutputTruncation, ScriptRunOutput};
use crate::errors::AppError;

const SNAPSHOT_FILE: &str = "output.json";
/// 快照里每路输出保留的上限：头 96KiB + 尾 32KiB。采集上限是 1MiB，长期留存不必占这么多；
/// 头大尾小的比例与采集一致（traceback 多在末尾，正文多在开头）。
const SNAPSHOT_HEAD_BYTES: usize = 96 * 1024;
const SNAPSHOT_TAIL_BYTES: usize = 32 * 1024;

fn dir_of(root: &Path, run_id: &str) -> PathBuf {
    root.join(run_id)
}

pub fn exists(root: &Path, run_id: &str) -> bool {
    dir_of(root, run_id).join(SNAPSHOT_FILE).is_file()
}

/// 写入快照；超过留存上限的输出再截一次头尾。
pub fn write(root: &Path, run_id: &str, output: &ScriptRunOutput) -> Result<(), AppError> {
    let (stdout, stdout_truncation) = clamp(
        &output.stdout,
        output.stdout_truncation,
        SNAPSHOT_HEAD_BYTES,
        SNAPSHOT_TAIL_BYTES,
    );
    let (stderr, stderr_truncation) = clamp(
        &output.stderr,
        output.stderr_truncation,
        SNAPSHOT_HEAD_BYTES,
        SNAPSHOT_TAIL_BYTES,
    );
    let snapshot = ScriptRunOutput {
        stdout,
        stderr,
        stdout_truncation,
        stderr_truncation,
    };
    let dir = dir_of(root, run_id);
    std::fs::create_dir_all(&dir).map_err(|e| AppError::InternalError {
        message: format!("create run output dir: {e}"),
    })?;
    let json = serde_json::to_string(&snapshot).map_err(|e| AppError::InternalError {
        message: format!("serialize run output: {e}"),
    })?;
    std::fs::write(dir.join(SNAPSHOT_FILE), json).map_err(|e| AppError::InternalError {
        message: format!("write run output: {e}"),
    })?;
    Ok(())
}

/// 读出快照；没有文件返回 None。`run_id` 来自 IPC，只接受 UUID 形式——它会被拼进路径。
pub fn read(root: &Path, run_id: &str) -> Result<Option<ScriptRunOutput>, AppError> {
    if Uuid::parse_str(run_id).is_err() {
        return Err(AppError::coded("scripts.run_output_missing", run_id));
    }
    let path = dir_of(root, run_id).join(SNAPSHOT_FILE);
    let json = match std::fs::read_to_string(&path) {
        Ok(json) => json,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(AppError::InternalError {
                message: format!("read run output {}: {e}", path.display()),
            });
        }
    };
    let output = serde_json::from_str(&json).map_err(|e| AppError::InternalError {
        message: format!("parse run output {}: {e}", path.display()),
    })?;
    Ok(Some(output))
}

pub fn remove(root: &Path, run_id: &str) -> std::io::Result<()> {
    match std::fs::remove_dir_all(dir_of(root, run_id)) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// 删掉已经没有对应历史记录的快照目录（历史按条数裁剪后留下的）。
pub fn remove_orphans(root: &Path, live: &[String]) -> std::io::Result<()> {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name();
        if !live.iter().any(|id| name == id.as_str()) {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
    Ok(())
}

/// 按字节上限留头尾，不劈开字符。原本就被采集截断的，总量仍记进程实际输出；
/// 这里才截掉的，总量记采集到的字节数。
fn clamp(
    text: &str,
    truncation: Option<OutputTruncation>,
    head: usize,
    tail: usize,
) -> (String, Option<OutputTruncation>) {
    if text.len() <= head + tail {
        return (text.to_string(), truncation);
    }
    let head_end = floor_boundary(text, head);
    let tail_start = ceil_boundary(text, text.len() - tail);
    let kept_bytes = (head_end + text.len() - tail_start) as i64;
    let total_bytes = truncation
        .map(|t| t.total_bytes)
        .unwrap_or(text.len() as i64);
    (
        format!("{}\n{}", &text[..head_end], &text[tail_start..]),
        Some(OutputTruncation {
            total_bytes,
            kept_bytes,
        }),
    )
}

fn floor_boundary(text: &str, mut index: usize) -> usize {
    index = index.min(text.len());
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn ceil_boundary(text: &str, mut index: usize) -> usize {
    while !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn output(stdout: &str) -> ScriptRunOutput {
        ScriptRunOutput {
            stdout: stdout.to_string(),
            stderr: String::new(),
            stdout_truncation: None,
            stderr_truncation: None,
        }
    }

    #[test]
    fn write_read_remove_roundtrip() {
        let root = TempDir::new("snapshots");
        let run_id = Uuid::new_v4().to_string();

        assert!(!exists(root.path(), &run_id));
        assert_eq!(read(root.path(), &run_id).expect("no file yet"), None);

        write(root.path(), &run_id, &output("hello")).expect("write");
        assert!(exists(root.path(), &run_id));
        let read_back = read(root.path(), &run_id)
            .expect("read")
            .expect("snapshot present");
        assert_eq!(read_back.stdout, "hello");

        remove(root.path(), &run_id).expect("remove");
        assert!(!exists(root.path(), &run_id));
        // 重复删除无害
        remove(root.path(), &run_id).expect("remove again");
    }

    #[test]
    fn oversized_output_is_trimmed_to_head_and_tail() {
        let root = TempDir::new("snapshots");
        let run_id = Uuid::new_v4().to_string();
        // 每行 5 字节的中英混排，总长超过 128KiB：头尾各留一段，且不劈开字符
        let line = "界a\n";
        let volume = line.repeat(SNAPSHOT_HEAD_BYTES / line.len() + SNAPSHOT_TAIL_BYTES + 10);
        let source = ScriptRunOutput {
            stdout_truncation: Some(OutputTruncation {
                total_bytes: 9_000_000,
                kept_bytes: volume.len() as i64,
            }),
            ..output(&volume)
        };

        write(root.path(), &run_id, &source).expect("write");
        let back = read(root.path(), &run_id)
            .expect("read")
            .expect("snapshot present");

        let truncation = back.stdout_truncation.expect("snapshot is trimmed");
        assert_eq!(truncation.total_bytes, 9_000_000, "process total is kept");
        assert!(back.stdout.starts_with(line));
        assert!(back.stdout.ends_with(line));
        assert!(
            back.stdout.len() <= SNAPSHOT_HEAD_BYTES + SNAPSHOT_TAIL_BYTES + line.len(),
            "only head and tail plus at most one partial line"
        );
        // 头尾的上限落在字符中间时退到字符边界，不出现替换字符
        assert!(!back.stdout.contains('\u{FFFD}'));
        assert_eq!(back.stderr_truncation, None);
    }

    #[test]
    fn read_rejects_run_id_that_is_not_a_uuid() {
        let root = TempDir::new("snapshots");
        std::fs::write(root.path().join("secret.json"), b"{}").expect("decoy");

        // 运行 id 来自 IPC 且会被拼进路径：不是 UUID 的一律拒绝，包括想往上走的
        for bad in ["../secret", "..\\secret", "not-a-uuid", ""] {
            let err = read(root.path(), bad).expect_err("run id must be a uuid");
            assert!(
                matches!(
                    &err,
                    AppError::Coded { code: "scripts.run_output_missing", message }
                        if message == bad
                ),
                "{bad:?}: {err:?}"
            );
        }
    }

    #[test]
    fn remove_orphans_keeps_directories_of_live_records() {
        let root = TempDir::new("snapshots");
        let live = Uuid::new_v4().to_string();
        let orphan = Uuid::new_v4().to_string();
        for id in [&live, &orphan] {
            write(root.path(), id, &output("x")).expect("write");
        }
        std::fs::write(root.path().join("stray.txt"), b"x").expect("stray file");

        remove_orphans(root.path(), std::slice::from_ref(&live)).expect("cleanup");

        assert!(exists(root.path(), &live));
        assert!(!root.path().join(&orphan).exists());
        assert!(
            root.path().join("stray.txt").is_file(),
            "files are left alone"
        );
    }

    #[test]
    fn clamp_reports_total_of_what_was_collected() {
        let long = "a".repeat(SNAPSHOT_HEAD_BYTES + SNAPSHOT_TAIL_BYTES + 5);
        let (text, truncation) = clamp(&long, None, SNAPSHOT_HEAD_BYTES, SNAPSHOT_TAIL_BYTES);
        assert_eq!(text.len(), SNAPSHOT_HEAD_BYTES + SNAPSHOT_TAIL_BYTES + 1);
        assert_eq!(
            truncation,
            Some(OutputTruncation {
                total_bytes: long.len() as i64,
                kept_bytes: (SNAPSHOT_HEAD_BYTES + SNAPSHOT_TAIL_BYTES) as i64,
            })
        );

        let (short, truncation) = clamp("short", None, 10, 10);
        assert_eq!((short.as_str(), truncation), ("short", None));
    }
}
