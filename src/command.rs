//! 零拷贝命令解析与 AST（对应第 02、03、05 章）。
//!
//! [`Command<'a>`] 的所有文本字段都直接借用自原始输入切片 `&'a str`：
//! 在成功解析任意合法命令时，**不会产生任何堆内存分配（Zero-Copy Parsing）**。

use crate::error::KvError;

/// MiniKV 支持的命令抽象语法树（AST）。
///
/// 生命周期参数 `'a` 将解析结果绑定到原始输入字符串的生命周期，
/// 编译器在编译期确保只要 `Command<'a>` 仍在使用，底层的输入缓冲区就不会被释放。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command<'a> {
    /// 写入键值对，可选附带过期时间（单位：毫秒）。
    ///
    /// 语法：`SET <key> <value>` 或 `SET <key> <value> EX <ttl_ms>`
    Set {
        key: &'a str,
        value: &'a str,
        ttl_ms: Option<u64>,
    },
    /// 按键查询值。
    ///
    /// 语法：`GET <key>`
    Get { key: &'a str },
    /// 删除指定键。
    ///
    /// 语法：`DEL <key>`
    Del { key: &'a str },
    /// 按前缀扫描有效键值对（省略前缀时扫描全部有效键）。
    ///
    /// 语法：`SCAN [prefix]`
    Scan { prefix: &'a str },
    /// 查询引擎运行时统计信息。
    ///
    /// 语法：`STATS`
    Stats,
}

impl<'a> Command<'a> {
    /// 将原始命令行文本解析为借用原缓冲区的 [`Command<'a>`]。
    ///
    /// 命令关键字不区分大小写（例如 `SET`、`set`、`Set` 均合法），
    /// 且全程使用 [`str::eq_ignore_ascii_case`] 避免分配临时 `String`。
    ///
    /// # 示例
    ///
    /// ```
    /// use rust_playground::Command;
    ///
    /// let cmd = Command::parse("SET session:1 active EX 500").unwrap();
    /// assert_eq!(
    ///     cmd,
    ///     Command::Set {
    ///         key: "session:1",
    ///         value: "active",
    ///         ttl_ms: Some(500),
    ///     }
    /// );
    /// ```
    pub fn parse(input: &'a str) -> Result<Command<'a>, KvError> {
        let mut tokens = input.split_whitespace();

        // 使用 `let ... else` 卫语句提前返回空命令错误，保持主流程扁平清晰
        let Some(verb) = tokens.next() else {
            return Err(KvError::EmptyCommand);
        };

        // 使用 match guard + eq_ignore_ascii_case 实现大小写无关且零堆分配的命令分派
        match verb {
            v if v.eq_ignore_ascii_case("SET") => Self::parse_set(&mut tokens),
            v if v.eq_ignore_ascii_case("GET") => Self::parse_get(&mut tokens),
            v if v.eq_ignore_ascii_case("DEL") => Self::parse_del(&mut tokens),
            v if v.eq_ignore_ascii_case("SCAN") => Self::parse_scan(&mut tokens),
            v if v.eq_ignore_ascii_case("STATS") => Self::parse_stats(&mut tokens),
            unknown => Err(KvError::UnknownCommand(unknown.to_string())),
        }
    }

    fn parse_set(tokens: &mut impl Iterator<Item = &'a str>) -> Result<Command<'a>, KvError> {
        let Some(key) = tokens.next() else {
            return Err(KvError::SyntaxError(
                "SET 需要提供 key 和 value，用法: SET <key> <value> [EX <ttl_ms>]".into(),
            ));
        };
        let Some(value) = tokens.next() else {
            return Err(KvError::SyntaxError(
                "SET 缺少 value，用法: SET <key> <value> [EX <ttl_ms>]".into(),
            ));
        };

        let ttl_ms = match tokens.next() {
            None => None,
            Some(opt) if opt.eq_ignore_ascii_case("EX") => {
                let Some(raw_ms) = tokens.next() else {
                    return Err(KvError::SyntaxError(
                        "EX 选项后必须提供毫秒数，用法: SET <key> <value> EX <ttl_ms>".into(),
                    ));
                };
                if let Some(extra) = tokens.next() {
                    return Err(KvError::SyntaxError(format!(
                        "SET 命令包含多余参数: `{extra}`"
                    )));
                }
                // `?` 自动借助 `From<ParseIntError> for KvError` 完成错误转换
                let ms: u64 = raw_ms.parse()?;
                if ms == 0 {
                    return Err(KvError::InvalidTtl("TTL 必须大于 0 毫秒".into()));
                }
                Some(ms)
            }
            Some(other) => {
                return Err(KvError::SyntaxError(format!(
                    "SET 不支持的选项 `{other}`，仅支持 `EX <ttl_ms>`"
                )));
            }
        };

        Ok(Command::Set { key, value, ttl_ms })
    }

    fn parse_get(tokens: &mut impl Iterator<Item = &'a str>) -> Result<Command<'a>, KvError> {
        let Some(key) = tokens.next() else {
            return Err(KvError::SyntaxError("GET 缺少 key，用法: GET <key>".into()));
        };
        if let Some(extra) = tokens.next() {
            return Err(KvError::SyntaxError(format!(
                "GET 命令包含多余参数: `{extra}`"
            )));
        }
        Ok(Command::Get { key })
    }

    fn parse_del(tokens: &mut impl Iterator<Item = &'a str>) -> Result<Command<'a>, KvError> {
        let Some(key) = tokens.next() else {
            return Err(KvError::SyntaxError("DEL 缺少 key，用法: DEL <key>".into()));
        };
        if let Some(extra) = tokens.next() {
            return Err(KvError::SyntaxError(format!(
                "DEL 命令包含多余参数: `{extra}`"
            )));
        }
        Ok(Command::Del { key })
    }

    fn parse_scan(tokens: &mut impl Iterator<Item = &'a str>) -> Result<Command<'a>, KvError> {
        let prefix = tokens.next().unwrap_or("");
        if let Some(extra) = tokens.next() {
            return Err(KvError::SyntaxError(format!(
                "SCAN 命令包含多余参数: `{extra}`"
            )));
        }
        Ok(Command::Scan { prefix })
    }

    fn parse_stats(tokens: &mut impl Iterator<Item = &'a str>) -> Result<Command<'a>, KvError> {
        if let Some(extra) = tokens.next() {
            return Err(KvError::SyntaxError(format!(
                "STATS 命令不接受参数，发现多余参数: `{extra}`"
            )));
        }
        Ok(Command::Stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_set_without_and_with_ttl() {
        assert_eq!(
            Command::parse("SET user:1 Alice"),
            Ok(Command::Set {
                key: "user:1",
                value: "Alice",
                ttl_ms: None,
            })
        );
        assert_eq!(
            Command::parse("  set   token:abc   xyz   ex   250  "),
            Ok(Command::Set {
                key: "token:abc",
                value: "xyz",
                ttl_ms: Some(250),
            })
        );
    }

    #[test]
    fn parse_get_del_scan_stats() {
        assert_eq!(Command::parse("GET user:1"), Ok(Command::Get { key: "user:1" }));
        assert_eq!(Command::parse("del user:1"), Ok(Command::Del { key: "user:1" }));
        assert_eq!(
            Command::parse("SCAN user:"),
            Ok(Command::Scan { prefix: "user:" })
        );
        assert_eq!(Command::parse("SCAN"), Ok(Command::Scan { prefix: "" }));
        assert_eq!(Command::parse("stats"), Ok(Command::Stats));
    }

    #[test]
    fn parse_is_truly_zero_copy() {
        let raw = String::from("SET greeting hello_rust EX 100");
        let base = raw.as_ptr() as usize;
        let end = base + raw.len();

        let Command::Set { key, value, ttl_ms } = Command::parse(&raw).unwrap() else {
            panic!("应解析为 Set 命令");
        };

        let key_ptr = key.as_ptr() as usize;
        let val_ptr = value.as_ptr() as usize;
        assert!(key_ptr >= base && key_ptr + key.len() <= end);
        assert!(val_ptr >= base && val_ptr + value.len() <= end);
        assert_eq!(ttl_ms, Some(100));
    }

    #[test]
    fn parse_error_cases() {
        assert_eq!(Command::parse("   \t  "), Err(KvError::EmptyCommand));
        assert_eq!(
            Command::parse("PING"),
            Err(KvError::UnknownCommand("PING".into()))
        );
        assert!(matches!(
            Command::parse("SET only_key"),
            Err(KvError::SyntaxError(_))
        ));
        assert!(matches!(
            Command::parse("SET k v PX 100"),
            Err(KvError::SyntaxError(_))
        ));
        assert!(matches!(
            Command::parse("SET k v EX"),
            Err(KvError::SyntaxError(_))
        ));
        assert!(matches!(
            Command::parse("SET k v EX 100 extra"),
            Err(KvError::SyntaxError(_))
        ));
        assert!(matches!(
            Command::parse("SET k v EX not_num"),
            Err(KvError::InvalidTtl(_))
        ));
        assert!(matches!(
            Command::parse("SET k v EX 0"),
            Err(KvError::InvalidTtl(_))
        ));
        assert!(matches!(Command::parse("GET"), Err(KvError::SyntaxError(_))));
        assert!(matches!(
            Command::parse("GET a b"),
            Err(KvError::SyntaxError(_))
        ));
        assert!(matches!(
            Command::parse("STATS now"),
            Err(KvError::SyntaxError(_))
        ));
    }
}
