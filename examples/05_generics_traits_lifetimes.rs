//! 第 05 章示例：泛型、Trait（静态/动态分发）与生命周期
//! 运行方式：`cargo run --example 05_generics_traits_lifetimes`
//! 测试方式：`cargo test --example 05_generics_traits_lifetimes`

use std::fmt::{self, Display};
use std::mem::size_of;

// ============================================================
// 一、泛型结构体与特化方法实现
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq)]
struct MetricPoint<T> {
    x: T,
    y: T,
}

/// 针对所有类型 T 的通用方法
impl<T> MetricPoint<T> {
    fn new(x: T, y: T) -> Self {
        Self { x, y }
    }

    fn x(&self) -> &T {
        &self.x
    }
}

/// 仅针对具体类型 MetricPoint<f64> 特化的方法（i32 版本不会有此方法）
impl MetricPoint<f64> {
    fn distance_from_origin(&self) -> f64 {
        (self.x.powi(2) + self.y.powi(2)).sqrt()
    }
}

/// 泛型函数：编译期单态化，零运行时开销
fn largest<T: PartialOrd>(items: &[T]) -> Option<&T> {
    let mut iter = items.iter();
    let mut max = iter.next()?;
    for item in iter {
        if item > max {
            max = item;
        }
    }
    Some(max)
}

// ============================================================
// 二、Trait 定义、默认实现、约束语法与 From/Into
// ============================================================

trait Summary {
    /// 必须由实现方提供的方法
    fn author(&self) -> &str;

    /// 默认方法实现：内部可调用同 Trait 的其他方法，实现方可选择直接沿用或覆写
    fn summarize(&self) -> String {
        format!("(来自 {} 的动态摘要)", self.author())
    }
}

#[derive(Debug, Default)]
struct NewsArticle {
    headline: String,
    author: String,
}

impl Summary for NewsArticle {
    fn author(&self) -> &str {
        &self.author
    }

    fn summarize(&self) -> String {
        format!("《{}》 — by {}", self.headline, self.author)
    }
}

impl Display for NewsArticle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.summarize())
    }
}

#[derive(Debug)]
struct CommitLog {
    hash: String,
    author: String,
    message: String,
}

/// 直接复用 Summary 的默认 summarize() 实现！
impl Summary for CommitLog {
    fn author(&self) -> &str {
        &self.author
    }
}

impl Display for CommitLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {} ({})", self.hash, self.message, self.author)
    }
}

/// 实现 From<CommitLog> for NewsArticle：标准库会自动免费提供 Into<NewsArticle>！
impl From<CommitLog> for NewsArticle {
    fn from(commit: CommitLog) -> Self {
        Self {
            headline: format!("发布说明 {} ({})", commit.message, commit.hash),
            author: commit.author,
        }
    }
}

/// 写法 1：impl Trait 语法糖（适合简洁单参数）
fn print_brief(item: &impl Summary) {
    println!("  [impl Trait] {}", item.summarize());
}

/// 写法 2：标准泛型约束（强约束两个参数必须是同一具体类型 T）
fn print_same_kind_pair<T: Summary>(a: &T, b: &T) {
    println!("  [同构泛型约束] A={} | B={}", a.summarize(), b.summarize());
}

/// 写法 3：where 从句（多约束场景保持函数签名整洁）
fn print_detailed<T>(item: &T)
where
    T: Summary + Display,
{
    println!("  [where 约束] Display=\"{item}\" | Author={}", item.author());
}

/// impl Trait 作为返回值：隐藏具体类型（所有分支必须返回同一种具体类型）
fn create_default_article() -> impl Summary {
    NewsArticle {
        headline: String::from("Rust 2024 Edition 正式发布"),
        author: String::from("Rust Core Team"),
    }
}

// ============================================================
// 三、静态分发 vs 动态分发（Trait 对象 &dyn / Box<dyn>）
// ============================================================

trait Notifier {
    fn channel_name(&self) -> &'static str;
    fn send(&self, msg: &str) -> String;
}

struct EmailNotifier {
    address: String,
}

impl Notifier for EmailNotifier {
    fn channel_name(&self) -> &'static str {
        "Email"
    }

    fn send(&self, msg: &str) -> String {
        format!("[Email -> {}] {msg}", self.address)
    }
}

struct SmsNotifier {
    phone: String,
}

impl Notifier for SmsNotifier {
    fn channel_name(&self) -> &'static str {
        "SMS"
    }

    fn send(&self, msg: &str) -> String {
        format!("[SMS -> {}] {msg}", self.phone)
    }
}

/// 静态分发：编译期单态化，零虚表开销，可内联
fn broadcast_static<T: Notifier>(notifier: &T, msg: &str) -> String {
    notifier.send(msg)
}

/// 动态分发：接收异构 Trait 对象切片，运行时通过 VTable 分发调用
fn broadcast_dynamic(notifiers: &[Box<dyn Notifier>], msg: &str) -> Vec<String> {
    notifiers
        .iter()
        .map(|n| format!("({}) {}", n.channel_name(), n.send(msg)))
        .collect()
}

// ============================================================
// 四、生命周期（Lifetimes 'a）：函数契约、省略规则与结构体借用
// ============================================================

/// 显式生命周期标注：声明返回切片的存活期不超过 x 和 y 中较短的那个
fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() >= y.len() { x } else { y }
}

// 🧪 [动手实验 2]：取消下面 3 行注释，观察 E0106 (missing lifetime specifier)！
// 因为有两个输入引用，无法命中三条生命周期省略规则，编译器拒绝猜测返回值究竟借用自 a 还是 b：
// fn pick_longer_without_lifetime(a: &str, b: &str) -> &str {
//     if a.len() >= b.len() { a } else { b }
// }

/// 结构体持有引用：声明 Excerpt 实例绝不能活得比它所借用的源文本更久
#[derive(Debug, PartialEq)]
struct Excerpt<'a> {
    part: &'a str,
}

impl<'a> Excerpt<'a> {
    /// 命中省略规则 3：方法返回引用默认绑定到 `&self` 的生命周期，无需手写 `'a`
    fn announce_and_return_part(&self, announcement: &str) -> &str {
        println!("  [Excerpt 播报] {announcement}");
        self.part
    }
}

fn main() {
    println!("============================================================");
    println!("🦀 第 05 章：泛型、Trait 与生命周期");
    println!("============================================================\n");

    demo_generics_and_monomorphization();
    demo_traits_bounds_and_from_into();
    demo_static_vs_dynamic_dispatch();
    demo_lifetimes();
}

/// 1. 演示泛型函数、泛型结构体与单态化特化方法
fn demo_generics_and_monomorphization() {
    println!("--- [1] 泛型与编译期单态化 ---");

    let nums = [14, 92, 37, 68];
    let chars = ['r', 'u', 's', 't'];
    println!(
        "  单态化 largest<i32> = {:?}, largest<char> = {:?}",
        largest(&nums),
        largest(&chars)
    );

    let int_pt = MetricPoint::new(3, 4);
    let float_pt = MetricPoint::new(3.0_f64, 4.0_f64);
    println!(
        "  int_pt.x() = {}, float_pt 到原点距离 = {:.2}\n",
        int_pt.x(),
        float_pt.distance_from_origin()
    );
}

/// 2. 演示 Trait 默认方法、三种 Trait 约束写法与 From/Into 自动转换
fn demo_traits_bounds_and_from_into() {
    println!("--- [2] Trait、三种约束写法与 From/Into ---");

    let article_a = NewsArticle {
        headline: String::from("零成本抽象指南"),
        author: String::from("Alice"),
    };
    let article_b = NewsArticle {
        headline: String::from("Trait 组合实践"),
        author: String::from("Carol"),
    };
    let empty_article = NewsArticle::default();
    let commit = CommitLog {
        hash: String::from("a1b2c3d"),
        author: String::from("Bob"),
        message: String::from("feat: add custom error"),
    };

    print_brief(&article_a);
    print_brief(&commit); // 使用 Summary 默认实现
    print_same_kind_pair(&article_a, &article_b);
    print_detailed(&commit);
    println!("  [Default 派生] {empty_article:?}");

    let generated = create_default_article();
    println!("  [-> impl Summary] {}", generated.summarize());

    // 由 impl From<CommitLog> for NewsArticle 自动获赠的 .into()
    let converted: NewsArticle = commit.into();
    println!("  [From/Into 转换] {converted}\n");
}

/// 3. 演示静态分发 vs 动态分发及胖指针内存大小对比
fn demo_static_vs_dynamic_dispatch() {
    println!("--- [3] 静态分发 vs 动态分发（胖指针内存布局） ---");

    println!(
        "  指针大小对比: &EmailNotifier = {} 字节 (瘦指针), &dyn Notifier = {} 字节 (胖指针: data+vtable), Box<dyn Notifier> = {} 字节",
        size_of::<&EmailNotifier>(),
        size_of::<&dyn Notifier>(),
        size_of::<Box<dyn Notifier>>(),
    );

    let email = EmailNotifier {
        address: String::from("ops@example.com"),
    };
    println!(
        "  静态分发结果: {}",
        broadcast_static(&email, "服务健康检查通过")
    );

    // 异构集合：将不同具体类型装入同一个 Vec<Box<dyn Notifier>>
    let channels: Vec<Box<dyn Notifier>> = vec![
        Box::new(email),
        Box::new(SmsNotifier {
            phone: String::from("+86-13800138000"),
        }),
    ];
    for receipt in broadcast_dynamic(&channels, "磁盘使用率超过 85%") {
        println!("  动态分发结果: {receipt}");
    }
    println!();
}

/// 4. 演示生命周期契约、省略规则、结构体借用与 'static
fn demo_lifetimes() {
    println!("--- [4] 生命周期 ('a) 祛魅 ---");

    // 正常用法：res 在较短生命周期 inner 结束前使用完毕
    let outer = String::from("长生命周期字符串");
    {
        let inner = String::from("短作用域里的更长文本内容");
        let res = longest(outer.as_str(), inner.as_str());
        println!("  合法作用域内比较 longest => \"{res}\"");
    }

    // 🧪 [动手实验 1]：取消下面代码块注释，体验 E0597 (`short_lived` does not live long enough)！
    // 虽然运行期也许选中的是 outer，但函数契约规定返回值生命周期不能超过较短的 short_lived：
    // let dangling_result;
    // {
    //     let short_lived = String::from("短命局部变量");
    //     dangling_result = longest(outer.as_str(), short_lived.as_str());
    // }
    // println!("尝试在内层作用域结束后读取结果: {dangling_result}");

    // 结构体持有引用 + 省略规则 3
    let novel = String::from("Call me Ishmael. Some years ago...");
    let first_sentence = novel.split('.').next().unwrap_or("");
    let excerpt = Excerpt {
        part: first_sentence,
    };
    let quoted = excerpt.announce_and_return_part("提取首句零拷贝摘录");
    println!("  Excerpt 持有借用片段: \"{quoted}\"");

    // 'static 静态生命周期：存储在二进制只读数据段，贯穿程序全程
    let static_banner: &'static str = "Rust 的生命周期是编译期安全契约，不是运行时负担！";
    println!("  'static 字面量: \"{static_banner}\"");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generics_and_specialization() {
        assert_eq!(largest(&[3, 9, 2, 7]), Some(&9));
        assert_eq!(largest::<i32>(&[]), None);

        let pt = MetricPoint::new(3.0_f64, 4.0_f64);
        assert!((pt.distance_from_origin() - 5.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_trait_default_and_from_into() {
        let commit = CommitLog {
            hash: String::from("deadbeef"),
            author: String::from("Linus"),
            message: String::from("init"),
        };
        assert_eq!(commit.summarize(), "(来自 Linus 的动态摘要)");

        let article: NewsArticle = commit.into();
        assert_eq!(article.author(), "Linus");
        assert!(article.summarize().contains("deadbeef"));
    }

    #[test]
    fn test_dynamic_dispatch_heterogeneous_vec() {
        let channels: Vec<Box<dyn Notifier>> = vec![
            Box::new(EmailNotifier {
                address: String::from("a@b.com"),
            }),
            Box::new(SmsNotifier {
                phone: String::from("10086"),
            }),
        ];
        let results = broadcast_dynamic(&channels, "alert");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0], "(Email) [Email -> a@b.com] alert");
        assert_eq!(results[1], "(SMS) [SMS -> 10086] alert");
    }

    #[test]
    fn test_lifetimes_longest_and_excerpt() {
        let s1 = String::from("abcd");
        let s2 = "xyz";
        assert_eq!(longest(s1.as_str(), s2), "abcd");

        let source = String::from("First line. Second line.");
        let ex = Excerpt {
            part: source.split('.').next().unwrap(),
        };
        assert_eq!(ex.announce_and_return_part("test"), "First line");
    }
}
