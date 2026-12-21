//! 服务层。依赖方向：`scripts → languages`、`scripts → runtimes`、`runtimes → languages`、
//! `terminal → runtimes`（只用运行时的环境注入）；无环，终端不依赖脚本模块。

pub mod languages;
pub mod log_service;
pub mod ocr;
pub mod runtimes;
pub mod scripts;
pub mod settings_service;
pub mod terminal;
