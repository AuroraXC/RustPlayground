//! MiniKV 自定义错误体系（对应第 03、04、05 章）。
//!
//! 展示如何在零第三方依赖下，基于标准库构建符合 Rust 工程惯用法的强类型错误枚举：
//! - 实现 [`fmt::Display`] 提供面向用户/日志的清晰错误描述；
//! - 实现 [`std::error::Error`] 融入标准错误生态（可无缝装箱为 `Box<dyn Error>`）；
//! - 实现 [`From<ParseIntError>`] 配合 `?` 运算符完成错误自动转换。

use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

/// MiniKV 解析与执行过程中可能产生的全部错误类型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KvError {
    /// 输入的命令为空或仅包含空白字符。
    EmptyCommand,
    /// 键（key）为空字符串。
    EmptyKey,
    /// 未识别的命令名称。
    UnknownCommand(String),
    /// 命令参数数量或结构不符合语法规范。
    SyntaxError(String),
    /// TTL 参数无法解析为合法的正整数毫秒值，或发生时间溢出。
    InvalidTtl(String),
}

impl fmt::Display for KvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCommand => write!(f, "命令不能为空"),
            Self::EmptyKey => write!(f, "键（key）不能为空"),
            Self::UnknownCommand(cmd) => write!(f, "未知命令: `{cmd}`"),
            Self::SyntaxError(msg) => write!(f, "语法错误: {msg}"),
            Self::InvalidTtl(detail) => write!(f, "无效的 TTL 参数: {detail}"),
        }
    }
}

impl Error for KvError {}

impl From<ParseIntError> for KvError {
    fn from(err: ParseIntError) -> Self {
        Self::InvalidTtl(format!("无法解析为无符号整数毫秒值 ({err})"))
    }
}

/// 包内（`pub(crate)`）共享的键合法性校验辅助函数。
///
/// 演示 `pub(crate)` 可见性：仅对当前 crate 内部模块开放，不暴露给外部调用方。
pub(crate) fn validate_key(key: &str) -> Result<(), KvError> {
    if key.is_empty() {
        Err(KvError::EmptyKey)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_messages_are_readable() {
        assert_eq!(KvError::EmptyCommand.to_string(), "命令不能为空");
        assert_eq!(KvError::EmptyKey.to_string(), "键（key）不能为空");
        assert_eq!(
            KvError::UnknownCommand("PING".into()).to_string(),
            "未知命令: `PING`"
        );
        assert!(KvError::SyntaxError("缺少参数".into()).to_string().contains("缺少参数"));
    }

    #[test]
    fn from_parse_int_error_works_with_question_mark() {
        fn parse_ttl(raw: &str) -> Result<u64, KvError> {
            let ms: u64 = raw.parse()?;
            Ok(ms)
        }

        let err = parse_ttl("not_a_number").unwrap_err();
        assert!(matches!(err, KvError::InvalidTtl(_)));
        assert!(err.to_string().contains("无效的 TTL 参数"));
    }

    #[test]
    fn implements_std_error_trait() {
        let err: Box<dyn Error> = Box::new(KvError::EmptyKey);
        assert_eq!(err.to_string(), "键（key）不能为空");
    }
}
