//! 脚本库：CRUD + Python 进程执行（无沙盒）。
//!
//! 按职责分文件：crud（增删改查）/ settings（`scripts.*` 设置）/ run（运行编排 + 单飞策略）/
//! format（black 格式化）/ venv（venv 创建与删除）；validate（校验纯函数）、
//! prepare（运行准备纯函数 + 临时脚本守卫）、runner（执行内核：流式截断、取消令牌、
//! 运行注册表）。单飞策略在 run 层表达（registry 原子注册），内核对策略无感知。
//! venv 与解释器的解析、探测、列表在 `services::python_env`，与终端共用。

pub mod crud;
pub mod format;
pub mod prepare;
pub mod run;
pub mod runner;
pub mod settings;
pub mod validate;
pub mod venv;

/// 脚本库服务：各 impl 块按职责分布在 crud / settings / run / format / venv。
pub struct ScriptsService;
