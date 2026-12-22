//! 第 04 章示例：常用集合（Vec / String / HashMap）与错误处理哲学
//! 运行方式：`cargo run --example 04_collections_and_errors`
//! 测试方式：`cargo test --example 04_collections_and_errors`

use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

/// 利用枚举在同构的 Vec<T> 中安全存储异构数据（例如电子表格单元格）
#[derive(Debug, PartialEq)]
enum SpreadsheetCell {
    Int(i64),
    Float(f64),
    Text(String),
}

/// 业务配置结构体：演示通过 Result + ? 解析校验后的强类型数据
#[derive(Debug, PartialEq)]
struct ServerConfig {
    host: String,
    port: u16,
    max_connections: usize,
}

/// 零第三方依赖手写的自定义业务错误枚举
#[derive(Debug, PartialEq)]
enum ConfigError {
    EmptyInput,
    MissingField(&'static str),
    InvalidFormat(String),
    InvalidNumber(ParseIntError),
    PortOutOfRange(u16),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "配置内容为空"),
            Self::MissingField(field) => write!(f, "缺少必填配置项: {field}"),
            Self::InvalidFormat(line) => write!(f, "配置行格式非法（期望 key=value）: {line:?}"),
            Self::InvalidNumber(err) => write!(f, "数字解析失败: {err}"),
            Self::PortOutOfRange(port) => write!(f, "端口号 {port} 不合法（必须在 1..=65535）"),
        }
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidNumber(err) => Some(err),
            _ => None,
        }
    }
}

/// 实现 From<ParseIntError> 后，在返回 Result<_, ConfigError> 的函数中
/// 对 `.parse()` 结果直接使用 `?` 即可自动完成错误类型转换！
impl From<ParseIntError> for ConfigError {
    fn from(err: ParseIntError) -> Self {
        Self::InvalidNumber(err)
    }
}

fn main() {
    println!("============================================================");
    println!("🦀 第 04 章：常用集合与错误处理哲学");
    println!("============================================================\n");

    demo_vec_and_heterogeneous_enum();
    demo_string_utf8_and_concat();
    demo_hashmap_and_entry_api();
    demo_error_handling_and_question_mark();
}

/// 1. 演示 Vec<T> 扩容机制、with_capacity、安全 .get()、防悬垂引用与异构枚举
fn demo_vec_and_heterogeneous_enum() {
    println!("--- [1] Vec<T>：扩容机制、借用保护与异构枚举 ---");

    // 观察动态扩容时的容量与堆指针变化
    let mut dynamic = Vec::new();
    let mut realloc_count = 0;
    let mut last_cap = dynamic.capacity();
    for i in 0..10 {
        dynamic.push(i);
        if dynamic.capacity() != last_cap {
            realloc_count += 1;
            println!(
                "  Vec::new() 第 {realloc_count} 次分配/扩容: len={}, cap={}, ptr={:p}",
                dynamic.len(),
                dynamic.capacity(),
                dynamic.as_ptr()
            );
            last_cap = dynamic.capacity();
        }
    }

    // 预分配容量：全程仅 1 次堆分配，零搬迁开销
    let mut preallocated = Vec::with_capacity(10);
    let initial_ptr = preallocated.as_ptr();
    for i in 0..10 {
        preallocated.push(i);
    }
    println!(
        "  Vec::with_capacity(10): len={}, cap={}, 地址未搬迁={}",
        preallocated.len(),
        preallocated.capacity(),
        preallocated.as_ptr() == initial_ptr
    );

    // .get() 安全访问 vs [i] 下标访问
    println!(
        "  安全查询 .get(2) = {:?}, 越界查询 .get(99) = {:?}, 合法下标 [0] = {}",
        preallocated.get(2),
        preallocated.get(99),
        preallocated[0]
    );

    // 演示持有元素引用与扩容修改的冲突保护
    let mut nums = vec![10, 20, 30];
    let first_ref = &nums[0];
    println!("  读取首元素引用: first_ref = {first_ref}");
    // NLL 在上一行结束后释放了不可变借用 first_ref，因此后续 push 安全合法
    nums.push(40);

    // 🧪 [动手实验 1]：取消下面这行注释，会强行把不可变借用 first_ref 延续到 nums.push(40) 之后，
    // 立即触发经典的 E0502 (cannot borrow `nums` as mutable because it is also borrowed as immutable)！
    // 这正是 Rust 在编译期拦截“Vec 扩容重分配导致悬垂指针”的铁证：
    // println!("尝试在 push 后继续使用旧引用: {first_ref}");

    // 利用枚举在 Vec 中存储异构数据
    let row = vec![
        SpreadsheetCell::Text(String::from("Rust 课程")),
        SpreadsheetCell::Int(2024),
        SpreadsheetCell::Float(99.5),
    ];
    print!("  异构表格行数据: ");
    for cell in &row {
        match cell {
            SpreadsheetCell::Int(n) => print!("[整数:{n}] "),
            SpreadsheetCell::Float(f) => print!("[浮点:{f:.1}] "),
            SpreadsheetCell::Text(s) => print!("[文本:\"{s}\"] "),
        }
    }
    println!("\n");
}

/// 2. 演示 String 的 UTF-8 变长本质、.bytes()/.chars() 与拼接方式
fn demo_string_utf8_and_concat() {
    println!("--- [2] String 深入：UTF-8 变长编码与安全拼接 ---");

    let sample = String::from("A中🦀");
    println!(
        "  字符串 \"{sample}\": 字节长度 len() = {}，Unicode 字符数 = {}",
        sample.len(),
        sample.chars().count()
    );

    // 按原始字节遍历
    let raw_bytes: Vec<String> = sample.bytes().map(|b| format!("0x{b:02X}")).collect();
    println!("  .bytes() 原始 UTF-8 字节: [{}]", raw_bytes.join(", "));

    // 按 Unicode 标量值遍历，并打印各自占用的 UTF-8 字节数
    print!("  .chars() 逐字符解剖: ");
    for ch in sample.chars() {
        print!("'{ch}'({}B) ", ch.len_utf8());
    }
    println!();

    // 🧪 [动手实验 2]：取消下一行注释，观察 E0277 (the type `str` cannot be indexed by `{integer}`)
    // Rust 拒绝把 O(n) 且可能切碎多字节字符的操作伪装成 O(1) 的下标索引：
    // let first_char = sample[0];

    // 拼接对比：+ 会 Move 走左侧 String 的所有权，format! 则完全只借用
    let prefix = String::from("Hello");
    let suffix = String::from("Rust");
    let formatted = format!("{prefix}, {suffix}!"); // 两者所有权都完整保留
    let moved_concat = prefix + " " + &suffix; // prefix 被 Move 进 add(self, &str)，此后不可再用
    println!("  format! 拼接（不转移所有权）: \"{formatted}\"");
    println!("  `+` 拼接（Move 走 prefix，复用堆缓冲区）: \"{moved_concat}\"（suffix 仍可用: \"{suffix}\"）\n");
}

/// 3. 演示 HashMap 所有权规则与 Entry API（词频统计 + 惰性初始化）
fn demo_hashmap_and_entry_api() {
    println!("--- [3] HashMap<K, V> 与 Entry API ---");

    // 所有权演示：插入 String 键值时会发生 Move
    let mut env_vars = HashMap::new();
    let key = String::from("APP_MODE");
    let val = String::from("production");
    env_vars.insert(key, val);
    // 此时 key 和 val 均已移交所有权给 env_vars
    println!(
        "  查询 APP_MODE = {:?}, 查询未知键 = {:?}",
        env_vars.get("APP_MODE"),
        env_vars.get("DEBUG")
    );

    // Entry API 实战 1：词频统计
    let text = "rust is fast rust is safe memory safe and fast";
    let counts = count_words(text);
    let mut sorted_counts: Vec<(&str, usize)> = counts.into_iter().collect();
    sorted_counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    println!("  Entry API 词频统计: {sorted_counts:?}");

    // Entry API 实战 2：and_modify + or_insert_with 惰性分组聚合
    let logs = [("auth", 200), ("api", 500), ("auth", 401), ("api", 200)];
    let mut grouped: HashMap<&str, Vec<u16>> = HashMap::new();
    for (service, status) in logs {
        grouped
            .entry(service)
            .and_modify(|codes| codes.push(status))
            .or_insert_with(|| vec![status]);
    }
    println!(
        "  Entry API 惰性分组: auth={:?}, api={:?}\n",
        grouped.get("auth").map(Vec::as_slice).unwrap_or(&[]),
        grouped.get("api").map(Vec::as_slice).unwrap_or(&[])
    );
}

/// 使用 Entry API 一行核心逻辑统计词频（零二次哈希查找）
fn count_words(text: &str) -> HashMap<&str, usize> {
    let mut counts = HashMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word).or_insert(0) += 1;
    }
    counts
}

/// 4. 演示 Result<T, E>、? 运算符自动转换与自定义业务错误枚举
fn demo_error_handling_and_question_mark() {
    println!("--- [4] 错误处理哲学：Result<T, E>、? 运算符与自定义错误 ---");

    let cases = [
        ("正常配置", "host=127.0.0.1\nport=8080\nmax_connections=256"),
        ("空输入", "   \n  "),
        ("格式损坏", "host=127.0.0.1\nport_without_equals"),
        ("数字非法（由 ? 经 From<ParseIntError> 自动转换）", "host=127.0.0.1\nport=not_a_num\nmax_connections=64"),
        ("业务校验失败（端口 0）", "host=127.0.0.1\nport=0\nmax_connections=64"),
        ("缺少字段", "host=127.0.0.1\nport=8080"),
    ];

    for (label, raw) in cases {
        match parse_server_config(raw) {
            Ok(cfg) => println!("  ✅ [{label}] 解析成功 => {cfg:?}"),
            Err(err) => {
                print!("  ❌ [{label}] 解析失败 => {err}");
                if let Some(root_cause) = err.source() {
                    print!(" (底层根因: {root_cause})");
                }
                println!();
            }
        }
    }

    // 演示工程中合法使用 expect 的场景：硬编码常量在逻辑上 100% 合法，并用文字说明不变量
    let default_port: u16 = "8080".parse().expect("硬编码默认端口 8080 必为合法 u16");
    println!("  💡 合法使用 expect 表达硬编码不变量: default_port = {default_port}");

    // 🧪 [动手实验 3]：取消下一行注释，观察在返回 `()` 的函数中直接使用 `?` 会触发 E0277
    // (the `?` operator can only be used in a function that returns `Result` or `Option`)：
    // let _cfg = parse_server_config("host=localhost\nport=8080\nmax_connections=10")?;
}

/// 使用 `?` 串联格式检查、数字解析（ParseIntError 自动转 ConfigError）与业务规则校验
fn parse_server_config(input: &str) -> Result<ServerConfig, ConfigError> {
    if input.trim().is_empty() {
        return Err(ConfigError::EmptyInput);
    }

    let mut kv = HashMap::new();
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (k, v) = trimmed
            .split_once('=')
            .ok_or_else(|| ConfigError::InvalidFormat(trimmed.to_string()))?;
        kv.insert(k.trim(), v.trim());
    }

    let host = kv
        .get("host")
        .ok_or(ConfigError::MissingField("host"))?
        .to_string();

    // 关键观察：.parse::<u16>() 返回 Result<u16, ParseIntError>
    // 末尾的 `?` 自动调用 From<ParseIntError>::from 转为 ConfigError::InvalidNumber！
    let port: u16 = kv
        .get("port")
        .ok_or(ConfigError::MissingField("port"))?
        .parse()?;

    if port == 0 {
        return Err(ConfigError::PortOutOfRange(port));
    }

    let max_connections: usize = kv
        .get("max_connections")
        .ok_or(ConfigError::MissingField("max_connections"))?
        .parse()?;

    Ok(ServerConfig {
        host,
        port,
        max_connections,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_count_words_entry_api() {
        let counts = count_words("rust go rust python rust go");
        assert_eq!(counts.get("rust"), Some(&3));
        assert_eq!(counts.get("go"), Some(&2));
        assert_eq!(counts.get("python"), Some(&1));
        assert_eq!(counts.get("java"), None);
    }

    #[test]
    fn test_parse_server_config_success() {
        let raw = "# 注释行\nhost = 0.0.0.0\nport = 3000\nmax_connections = 1024\n";
        let cfg = parse_server_config(raw).expect("合法配置应解析成功");
        assert_eq!(
            cfg,
            ServerConfig {
                host: String::from("0.0.0.0"),
                port: 3000,
                max_connections: 1024,
            }
        );
    }

    #[test]
    fn test_parse_server_config_errors() {
        assert_eq!(parse_server_config("   "), Err(ConfigError::EmptyInput));
        assert_eq!(
            parse_server_config("host=127.0.0.1\nbad_line"),
            Err(ConfigError::InvalidFormat(String::from("bad_line")))
        );
        assert_eq!(
            parse_server_config("host=127.0.0.1\nport=8080"),
            Err(ConfigError::MissingField("max_connections"))
        );
        assert_eq!(
            parse_server_config("host=127.0.0.1\nport=0\nmax_connections=10"),
            Err(ConfigError::PortOutOfRange(0))
        );

        // 验证 ParseIntError 经 `?` 自动转换为 ConfigError::InvalidNumber 且保留 source()
        let err = parse_server_config("host=127.0.0.1\nport=abc\nmax_connections=10")
            .expect_err("非数字端口应返回 InvalidNumber");
        assert!(matches!(err, ConfigError::InvalidNumber(_)));
        assert!(err.source().is_some());
    }
}
