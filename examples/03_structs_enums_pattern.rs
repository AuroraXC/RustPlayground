//! 第 03 章示例：结构体、强类型枚举、Option 与模式匹配
//! 运行方式：`cargo run --example 03_structs_enums_pattern`
//! 测试方式：`cargo test --example 03_structs_enums_pattern`

/// Newtype 元组结构体：用零成本类型包装防止物理单位混用
#[derive(Debug, Clone, Copy, PartialEq)]
struct Milliseconds(u64);

/// 演示消耗 `self` 所有权的状态转换：草稿文章 -> 已发布文章
#[derive(Debug)]
struct DraftArticle {
    title: String,
    content: String,
}

#[derive(Debug)]
struct PublishedArticle {
    title: String,
    content: String,
    views: u64,
}

impl DraftArticle {
    /// 关联函数构造器
    fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            content: String::new(),
        }
    }

    /// `&mut self`：原地修改草稿内容
    fn write_paragraph(&mut self, text: &str) {
        if !self.content.is_empty() {
            self.content.push('\n');
        }
        self.content.push_str(text);
    }

    /// `self`（按值接收，消耗所有权！）：发布后草稿不复存在，转化为 PublishedArticle
    /// 在编译期 100% 杜绝“发布后继续偷偷改草稿”或“同一篇草稿重复发布两次”！
    fn publish(self) -> PublishedArticle {
        PublishedArticle {
            title: self.title,
            content: self.content,
            views: 0,
        }
    }
}

impl PublishedArticle {
    fn record_view(&mut self) {
        self.views += 1;
    }

    fn summary(&self) -> String {
        format!("《{}》(阅读量: {}, 正文 {} 字节)", self.title, self.views, self.content.len())
    }
}

/// 代数数据类型（和类型）：每个变体可携带截然不同形态的数据
#[derive(Debug)]
enum NetworkEvent {
    Connected { peer_ip: String, latency: Milliseconds },
    MessageReceived(String),
    Heartbeat(u32),
    Disconnected { code: u16, reason: Option<String> },
}

impl NetworkEvent {
    /// 为枚举直接定义方法：使用丰富的 match 解构、守卫与 @ 绑定
    fn describe(&self) -> String {
        match self {
            Self::Connected { peer_ip, latency } if latency.0 > 200 => {
                format!("⚠️ 高延迟连接来自 {peer_ip} ({} ms)", latency.0)
            }
            Self::Connected { peer_ip, latency } => {
                format!("✅ 正常连接来自 {peer_ip} ({} ms)", latency.0)
            }
            Self::MessageReceived(msg) => format!("📩 收到消息: \"{msg}\""),
            Self::Heartbeat(seq @ 1..=3) => format!("💓 初始握手心跳 #{seq}"),
            Self::Heartbeat(seq) => format!("💓 常规心跳 #{seq}"),
            Self::Disconnected {
                code: code @ 1000..=1001,
                ..
            } => format!("👋 正常关闭连接 (code={code})"),
            Self::Disconnected { code, reason } => {
                let detail = reason.as_deref().unwrap_or("未知原因");
                format!("❌ 异常断开 (code={code}, reason={detail})")
            }
        }
    }
}

fn main() {
    println!("============================================================");
    println!("🦀 第 03 章：结构体、枚举与模式匹配");
    println!("============================================================\n");

    demo_struct_and_typestate();
    demo_enum_and_pattern_matching();
    demo_option_and_let_else();
}

/// 1. 演示结构体方法与 `self` 所有权状态转移
fn demo_struct_and_typestate() {
    println!("--- [1] 结构体与所有权状态转换 (Draft -> Published) ---");

    let mut draft = DraftArticle::new("深入理解 Rust 代数数据类型");
    draft.write_paragraph("第一段：结构体是积类型，枚举是和类型。");
    draft.write_paragraph("第二段：让非法状态在编译期无法表示！");

    // 调用 publish(self) 消耗掉 draft，产出 published
    let mut published = draft.publish();

    // 🧪 [动手实验]：取消下一行注释，体验 `self` 消耗所有权后防止对旧草稿二次操作的编译期保护！
    // draft.write_paragraph("试图在发布后继续篡改草稿");

    published.record_view();
    published.record_view();
    println!("已发布文章摘要: {}\n", published.summary());
}

/// 2. 演示枚举、详尽 match（守卫、@ 绑定、区间、结构体解构）与 matches! 宏
fn demo_enum_and_pattern_matching() {
    println!("--- [2] 强类型枚举与高阶 match 模式匹配 ---");

    let events = [
        NetworkEvent::Connected {
            peer_ip: String::from("10.0.0.12"),
            latency: Milliseconds(18),
        },
        NetworkEvent::Connected {
            peer_ip: String::from("203.0.113.9"),
            latency: Milliseconds(360),
        },
        NetworkEvent::Heartbeat(1),
        NetworkEvent::MessageReceived(String::from("PING")),
        NetworkEvent::Disconnected {
            code: 1000,
            reason: None,
        },
        NetworkEvent::Disconnected {
            code: 1006,
            reason: Some(String::from("Connection reset by peer")),
        },
    ];

    for event in &events {
        let is_disconnect = matches!(event, NetworkEvent::Disconnected { .. });
        println!("{} [断开事件={is_disconnect}]", event.describe());
    }
    println!();
}

/// 3. 演示 Option<T> 组合子与现代 Rust `let ... else` 扁平化卫语句
fn demo_option_and_let_else() {
    println!("--- [3] Option<T> 链式处理与 let-else 卫语句 ---");

    for raw in ["port=8080", "port=invalid", "host=localhost", "port=0"] {
        println!("解析配置项 {raw:?} => {:?}", parse_non_zero_port(raw));
    }

    // while let 演示：优雅排空栈结构
    let mut stack = vec!["任务A", "任务B", "任务C"];
    print!("while let 依次出栈: ");
    while let Some(task) = stack.pop() {
        print!("[{task}] ");
    }
    println!();
}

/// 使用 `let ... else` 保持主逻辑完全零缩进嵌套！
fn parse_non_zero_port(config_line: &str) -> Option<u16> {
    // 1) 如果不是以 "port=" 开头，立即提前返回 None
    let Some(num_str) = config_line.strip_prefix("port=") else {
        return None;
    };

    // 2) 用 Option 组合子 filter 过滤掉 0 号端口
    num_str.parse::<u16>().ok().filter(|&port| port > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_article_lifecycle() {
        let mut draft = DraftArticle::new("Test");
        draft.write_paragraph("Hello");
        let mut pub_art = draft.publish();
        pub_art.record_view();
        assert_eq!(pub_art.views, 1);
        assert_eq!(pub_art.content, "Hello");
    }

    #[test]
    fn test_parse_non_zero_port() {
        assert_eq!(parse_non_zero_port("port=8080"), Some(8080));
        assert_eq!(parse_non_zero_port("port=0"), None);
        assert_eq!(parse_non_zero_port("port=abc"), None);
        assert_eq!(parse_non_zero_port("host=8080"), None);
    }
}
