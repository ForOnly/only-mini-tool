//! 测试共用的小工具。

use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};

/// 带自动清理的临时目录；按路径用即可。
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("omt-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl DerefMut for TempDir {
    fn deref_mut(&mut self) -> &mut Path {
        &mut self.0
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

/// 单元测试用的密钥库：测试构建里它是进程内的内存实现，这里只是定下服务名。
/// 会走到默认设置、OCR 设置的夹具都要先调它
pub fn init_secret_store() {
    crate::infrastructure::secret_store::init("test");
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
