//! 第 06 章示例：闭包、迭代器与函数式零成本抽象
//! 运行方式：`cargo run --example 06_closures_and_iterators`
//! 测试方式：`cargo test --example 06_closures_and_iterators`

use std::num::ParseIntError;

fn main() {
    println!("============================================================");
    println!("🦀 第 06 章：闭包、迭代器与函数式零成本抽象");
    println!("============================================================\n");

    demo_closure_capture_and_traits();
    demo_move_closure_and_returning();
    demo_iter_modes_and_laziness();
    demo_combinators_and_result_collect();
    demo_custom_iterator();
}

/// 1. 演示闭包的类型推导、三种捕获方式以及 Fn / FnMut / FnOnce 约束差异
fn demo_closure_capture_and_traits() {
    println!("--- [1] 闭包捕获环境与 Fn / FnMut / FnOnce 三大 Trait ---");

    // 闭包类型自动推导：首次调用即锁定具体类型
    let double = |x| x * 2;
    println!("类型自动推导: double(21) = {}", double(21));

    // 🧪 [动手实验 1]：闭包不是泛型函数！取消下一行注释，观察 E0308（已锁定为 i32，不能再传 f64）
    // println!("尝试传入不同类型: {}", double(3.14));

    // (a) Fn：仅不可变借用环境（&self），可任意多次只读调用
    let prefix = String::from("[LOG]");
    let format_msg = |msg: &str| format!("{prefix} {msg}");
    println!(
        "Fn 闭包两次调用: {} | {}",
        call_fn_twice(&format_msg, "init"),
        prefix // prefix 只是被不可变借用，外部依然可以安全读取
    );

    // (b) FnMut：可变借用环境（&mut self），每次调用都能修改内部捕获状态
    let mut call_count = 0;
    let mut record = |step: &str| {
        call_count += 1;
        println!("  -> FnMut 第 {call_count} 次执行: {step}");
    };
    call_fn_mut_twice(&mut record);
    println!("FnMut 执行完毕后，外部统计 call_count = {call_count}");

    // (c) FnOnce：在闭包体内把捕获的非 Copy 变量移出（消费），因此最多只能调用 1 次
    let secret_token = String::from("tok_live_9527");
    let consume_token = || {
        let owned = secret_token; // 所有权移出闭包，闭包只能执行这一次！
        format!("已销毁一次性凭证(长度={})", owned.len())
    };
    println!("FnOnce 消费调用: {}\n", call_fn_once(consume_token));

    // 🧪 [动手实验 2]：取消下面两行注释，观察 E0382 —— FnOnce 闭包被消费后无法二次调用！
    // let again = call_fn_once(consume_token);
    // println!("{again}");
}

/// 接收 Fn：最严格约束（只读、可安全并发多次调用）
fn call_fn_twice<F: Fn(&str) -> String>(f: &F, input: &str) -> String {
    format!("{} / {}", f(input), f("ready"))
}

/// 接收 FnMut：允许修改捕获状态的闭包（也兼容更强的 Fn）
fn call_fn_mut_twice<F: FnMut(&str)>(f: &mut F) {
    f("加载配置");
    f("启动监听");
}

/// 接收 FnOnce：最宽松约束（Fn、FnMut、FnOnce 三种闭包统统都能传进来！）
fn call_fn_once<F: FnOnce() -> String>(f: F) -> String {
    f()
}

/// 2. 演示 move 闭包强制转移所有权（返回闭包场景，并破除“move 就是 FnOnce”的误解）
fn demo_move_closure_and_returning() {
    println!("--- [2] move 闭包与返回闭包（impl Fn） ---");

    let make_multiplier = |factor: i32| -> Box<dyn Fn(i32) -> i32> {
        Box::new(move |x| x * factor)
    };
    let triple = make_multiplier(3);
    println!("动态分发闭包 triple(7) = {}", triple(7));

    // 更地道的零成本写法：通过 impl Fn 返回具体匿名闭包类型（无堆分配！）
    let greeter = make_greeter(String::from("欢迎学习 Rust"));
    // 注意：虽然内部用了 move 把 String 移进闭包，但闭包体只读取它，因此依然实现 Fn，可多次调用！
    println!("静态分发 impl Fn 第 1 次调用: {}", greeter("Alice"));
    println!("静态分发 impl Fn 第 2 次调用: {}\n", greeter("Bob"));
}

/// 返回一个拥有局部变量所有权的闭包：必须使用 move 将 title 移入闭包结构体
fn make_greeter(title: String) -> impl Fn(&str) -> String {
    move |name| format!("{title}, {name}!")
}

/// 3. 演示 .iter() / .iter_mut() / .into_iter() 三大迭代入口与惰性求值
fn demo_iter_modes_and_laziness() {
    println!("--- [3] iter / iter_mut / into_iter 与惰性求值 ---");

    // 惰性验证：只链式调用适配器而不消费，闭包一行都不会执行
    let mut visited = 0;
    let lazy_pipeline = [1, 2, 3].iter().map(|&x| {
        visited += 1;
        x * 10
    });
    // 此时尚未消费，但注意 lazy_pipeline 可变借用了 visited，需等消费后才能读 visited
    let materialized: Vec<i32> = lazy_pipeline.collect();
    println!("惰性流水线在 collect() 时才触发执行: visited = {visited}, 结果 = {materialized:?}");

    let mut scores = vec![60, 75, 90];

    // (1) .iter()：借用 &i32，原集合完好保留
    let max_before = scores.iter().copied().max().unwrap_or(0);
    println!(".iter() 只读扫描最大值 = {max_before}，原数组仍在: {scores:?}");

    // (2) .iter_mut()：可变借用 &mut i32，原地加分（零新内存分配）
    for score in scores.iter_mut() {
        *score = (*score + 5).min(100);
    }
    println!(".iter_mut() 原地调分后: {scores:?}");

    // (3) .into_iter()：夺取集合所有权，产出拥有的元素本身（此处演示 String 集合）
    let tags = vec![String::from("rust"), String::from("zero-cost")];
    let upper_tags: Vec<String> = tags
        .into_iter()
        .map(|s| s.to_uppercase())
        .collect();
    println!(".into_iter() 消费原 Vec 并转换: {upper_tags:?}\n");

    // 🧪 [动手实验 3]：tags 的所有权已被 into_iter() 消耗！取消下一行注释观察 E0382
    // println!("尝试访问已消费的 tags: {tags:?}");
}

/// 4. 高频链式适配器（filter_map / enumerate / zip / fold）与 Result 短路收集绝技
fn demo_combinators_and_result_collect() {
    println!("--- [4] 高频链式组合子与 Result 自动短路收集 ---");

    // (a) filter_map + enumerate + zip + fold 综合流水线
    let raw_prices = ["120", "N/A", "85", "bad", "200"];
    let discounts = [0.9_f64, 0.8, 0.5, 0.7]; // 刻意比有效元素多，测试 zip 对齐

    let final_total: f64 = raw_prices
        .iter()
        .filter_map(|s| s.parse::<f64>().ok()) // 过滤无法解析的脏数据并直接解包 Some
        .zip(discounts)                         // 与折扣数组一一配对：(120, 0.9), (85, 0.8), (200, 0.5)
        .enumerate()
        .fold(0.0, |acc, (idx, (price, rate))| {
            let discounted = price * rate;
            println!("  -> 第 {idx} 件有效商品: 原价 {price:.1} × {rate:.1} = {discounted:.1}");
            acc + discounted
        });
    println!("链式流水线折后总价: {final_total:.1}");

    // (b) 经典绝技：Iterator<Item = Result<T, E>> 直接 .collect::<Result<Vec<T>, E>>()
    let good_batch = ["10", "20", "30"];
    let bad_batch = ["10", "oops", "30"];

    println!("合法批次收集结果: {:?}", parse_all_ports(&good_batch));

    // 验证短路特性：遇到 "oops" 报错后，后面的 "30" 根本不会被解析！
    let mut parsed_steps = 0;
    let short_circuit: Result<Vec<u16>, ParseIntError> = bad_batch
        .iter()
        .map(|s| {
            parsed_steps += 1;
            s.parse::<u16>()
        })
        .collect();
    println!(
        "异常批次短路收集: {short_circuit:?}（共 3 项，但只尝试解析了 {parsed_steps} 项即短路停止！）\n"
    );
}

/// 利用标准库 FromIterator 实现，一行完成“全成功返回 Ok(Vec)，遇错立即短路返回 Err”
fn parse_all_ports(inputs: &[&str]) -> Result<Vec<u16>, ParseIntError> {
    inputs.iter().map(|s| s.parse::<u16>()).collect()
}

/// 自定义无限迭代器：斐波那契数列
struct Fibonacci {
    curr: u64,
    next: u64,
}

impl Fibonacci {
    fn new() -> Self {
        Self { curr: 0, next: 1 }
    }
}

impl Iterator for Fibonacci {
    type Item = u64;

    fn next(&mut self) -> Option<Self::Item> {
        let current = self.curr;
        // 使用 checked_add 防止 u64 溢出，溢出时返回 None 优雅终止迭代
        let new_next = self.curr.checked_add(self.next)?;
        self.curr = self.next;
        self.next = new_next;
        Some(current)
    }
}

/// 5. 演示为自定义结构体实现 Iterator，免费解锁标准库全套链式适配器
fn demo_custom_iterator() {
    println!("--- [5] 自定义 Iterator（无限斐波那契流 + 惰性截取） ---");

    let first_ten: Vec<u64> = Fibonacci::new().take(10).collect();
    println!("前 10 项斐波那契数: {first_ten:?}");

    // 组合 filter + take + sum：求前 5 个“大于 10 的偶数斐波那契数”之和
    let even_gt_10: Vec<u64> = Fibonacci::new()
        .filter(|&n| n > 10 && n % 2 == 0)
        .take(5)
        .collect();
    let sum: u64 = even_gt_10.iter().sum();
    println!("大于 10 的前 5 个偶数项: {even_gt_10:?}，总和 = {sum}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_move_closure_still_implements_fn() {
        let greet = make_greeter(String::from("Hi"));
        assert_eq!(greet("Rust"), "Hi, Rust!");
        assert_eq!(greet("World"), "Hi, World!");
    }

    #[test]
    fn test_result_collect_short_circuits() {
        assert_eq!(parse_all_ports(&["80", "443", "8080"]), Ok(vec![80, 443, 8080]));

        let mut steps = 0;
        let res: Result<Vec<u16>, _> = ["80", "bad", "443", "8080"]
            .iter()
            .map(|s| {
                steps += 1;
                s.parse::<u16>()
            })
            .collect();
        assert!(res.is_err());
        assert_eq!(steps, 2, "遇到第 2 个非法项后必须立即短路停止");
    }

    #[test]
    fn test_custom_fibonacci_iterator() {
        let seq: Vec<u64> = Fibonacci::new().take(8).collect();
        assert_eq!(seq, vec![0, 1, 1, 2, 3, 5, 8, 13]);

        // 与标准库 zip / enumerate 无缝组合
        let pairs: Vec<(usize, u64)> = Fibonacci::new().enumerate().skip(1).take(4).collect();
        assert_eq!(pairs, vec![(1, 1), (2, 1), (3, 2), (4, 3)]);
    }
}
