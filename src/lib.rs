//! # `rust_playground` —— MiniKV 内存键值存储引擎
//!
//! 本库是《第 09 章：工程化模块系统与 MiniKV 综合实战》的核心实现，
//! 零第三方依赖（仅使用 Rust 标准库 `std`），串联了所有权、生命周期、代数数据类型、
//! 自定义错误、`Trait`、迭代器链与并发原语等核心特性。
//!
//! ## 快速开始（文档即测试 `cargo test --doc`）
//!
//! ```
//! use rust_playground::{KvError, KvResponse, MiniKv};
//!
//! let kv = MiniKv::new();
//!
//! // 1. 通过文本命令写入与读取数据
//! assert_eq!(kv.execute("SET lang Rust"), Ok(KvResponse::Ok));
//! assert_eq!(kv.execute("SET lang:edition 2024"), Ok(KvResponse::Ok));
//! assert_eq!(
//!     kv.execute("GET lang"),
//!     Ok(KvResponse::Value(Some("Rust".to_string())))
//! );
//!
//! // 2. 按前缀扫描（自动按 key 字典序排列）
//! assert_eq!(
//!     kv.scan_prefix("lang"),
//!     vec![
//!         ("lang".to_string(), "Rust".to_string()),
//!         ("lang:edition".to_string(), "2024".to_string()),
//!     ]
//! );
//!
//! // 3. 非法命令返回强类型错误而非 panic
//! assert!(matches!(
//!     kv.execute("UNKNOWN foo"),
//!     Err(KvError::UnknownCommand(_))
//! ));
//!
//! // 4. 查看原子指标统计
//! let stats = kv.stats();
//! assert_eq!(stats.active_keys, 2);
//! assert_eq!(stats.writes, 2);
//! assert_eq!(stats.hits, 1);
//! ```

pub mod command;
pub mod error;
pub mod store;

// 通过 `pub use` 打造扁平、友好的外部公共 API（Facade 模式）
pub use command::Command;
pub use error::KvError;
pub use store::{KvResponse, KvStats, MiniKv};
