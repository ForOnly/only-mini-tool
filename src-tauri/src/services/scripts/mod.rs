//! 脚本库：CRUD + 脚本进程执行（无沙盒）。
//!
//! 按职责分文件：crud（增删改查、固定、复制副本）/ settings（`scripts.*` 设置）/
//! run（运行编排 + 并发策略）/ format（black 格式化）/ transfer（脚本包与代码文件的导入导出）/
//! snapshot（运行输出快照）；validate（校验纯函数）、prepare（运行准备纯函数：参数投影、
//! env 合并、cwd）、runner（执行内核：流式截断、取消令牌、运行登记表）。
//! 并发策略在 run 层表达（同一脚本单飞、总数有上限，registry 原子登记），内核对上限的取值无感知。
//! 语言怎么落文件、怎么启动在 `services::languages`，运行时在 `services::runtimes`。

pub mod crud;
pub mod format;
pub mod prepare;
pub mod run;
pub mod runner;
pub mod settings;
pub mod snapshot;
pub mod transfer;
pub mod validate;

/// 脚本库服务：各 impl 块按职责分布在 crud / settings / run / format / transfer。
pub struct ScriptsService;
