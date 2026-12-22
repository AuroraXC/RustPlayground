//! 第 02 章示例：所有权、移动语义、借用检查与切片
//! 运行方式：`cargo run --example 02_ownership_borrowing`
//! 测试方式：`cargo test --example 02_ownership_borrowing`

use std::mem::size_of;

fn main() {
    println!("============================================================");
    println!("🦀 第 02 章：所有权、移动语义与借用检查");
    println!("============================================================\n");

    demo_memory_layout_and_move();
    demo_borrowing_and_nll();
    demo_slices();
}

/// 1. 演示栈大小、Move 移动语义、Copy 与显式 Clone
fn demo_memory_layout_and_move() {
    println!("--- [1] 内存布局、Move vs Copy vs Clone ---");

    println!(
        "栈上大小对比: String = {} 字节 (ptr+len+cap), &str = {} 字节 (ptr+len), &String = {} 字节 (普通指针)",
        size_of::<String>(),
        size_of::<&str>(),
        size_of::<&String>(),
    );

    // 1) Copy 类型：纯栈数据自动按位复制
    let port_a: u16 = 8080;
    let port_b = port_a; // u16 实现了 Copy，port_a 依然有效
    println!("Copy 类型赋值后两者均有效: port_a = {port_a}, port_b = {port_b}");

    // 2) Move 类型：拥有堆内存的 String 默认转移所有权
    let s1 = String::from("Rust Ownership");
    let s2 = s1; // s1 的所有权移动 (Move) 给 s2，s1 立即失效！

    // 🧪 [动手实验 1]：取消下一行注释，观察经典的 E0382 (borrow of moved value: `s1`)
    // println!("尝试访问已移动的 s1: {s1}");

    println!("Move 之后由新所有者 s2 接管数据: \"{s2}\"");

    // 3) Clone：显式深拷贝堆数据，两个变量各自拥有独立的堆缓冲区
    let s3 = s2.clone();
    println!(
        "Clone 深拷贝后各自拥有独立堆地址: s2 ptr={:p}, s3 ptr={:p}\n",
        s2.as_ptr(),
        s3.as_ptr()
    );
}

/// 2. 演示共享借用 (&T)、独占可变借用 (&mut T) 与非词法作用域生命周期 (NLL)
fn demo_borrowing_and_nll() {
    println!("--- [2] 引用与借用（编译期读写锁）及 NLL ---");

    let mut log_buffer = String::from("[INFO] Server started");

    // 同一时刻允许多个不可变引用 (&T) 共存
    let reader_1 = &log_buffer;
    let reader_2 = &log_buffer;
    println!("多读者共存: len1={}, len2={}", reader_1.len(), reader_2.len());
    // 注意：reader_1 和 reader_2 在上一行之后再也未被使用，借用在此刻提前结束 (NLL)！

    // 因此现在可以安全地获取唯一的可变借用 (&mut T)
    append_timestamp(&mut log_buffer, "23:35:00");

    // 🧪 [动手实验 2]：如果在下面取消注释再次使用 reader_1，就会延长读锁寿命，触发 E0502 读写冲突！
    // println!("延长 reader_1 生命周期到可变借用之后: {reader_1}");

    println!("可变借用原地修改后的内容: \"{log_buffer}\"\n");
}

/// 通过可变引用原地修改调用者的 String，不夺走所有权
fn append_timestamp(buf: &mut String, ts: &str) {
    buf.push_str(" @ ");
    buf.push_str(ts);
}

/// 3. 演示字符串切片 (&str) 与通用数组切片 (&[T])
fn demo_slices() {
    println!("--- [3] 切片 (&str 与 &[T])：零拷贝安全视图 ---");

    let sentence = String::from("fearless concurrency in rust");

    // first_word 接收 &str：既能传 &String，也能直接传字符串字面量！
    let word1 = first_word(&sentence);
    let word2 = first_word("zero cost abstractions");

    // 🧪 [动手实验 3]：word1 借用了 sentence 的一部分；如果在打印 word1 前清空 sentence 会怎样？
    // 取消下面这行注释，看编译器如何阻止 C++ 中极易踩坑的“字符串视图悬垂指针”问题！
    // sentence.clear();

    println!("切片提取首词: word1 = \"{word1}\", word2 = \"{word2}\"");

    // UTF-8 中文字符串：按字符或安全边界访问
    let greeting = "你好🦀Rust";
    println!(
        "UTF-8 字符串 \"{greeting}\": 字节长度 len() = {}, Unicode 字符数 chars().count() = {}",
        greeting.len(),
        greeting.chars().count()
    );

    // 数组切片 &[i32]：同时支持定长数组和局部区间切片
    let scores = [78, 92, 85, 96, 88];
    println!(
        "全数组求和 = {}, 中间三个元素切片求和 = {}",
        sum_slice(&scores),
        sum_slice(&scores[1..4])
    );
}

/// 提取字符串中的第一个单词，返回绑定在输入切片上的子切片（零堆内存分配！）
fn first_word(s: &str) -> &str {
    for (idx, byte) in s.as_bytes().iter().enumerate() {
        if *byte == b' ' {
            return &s[..idx];
        }
    }
    s
}

/// 通用切片求和：签名使用 &[i32] 即可同时兼容数组 [i32; N]、Vec<i32> 和任意子切片
fn sum_slice(nums: &[i32]) -> i32 {
    let mut total = 0;
    for &n in nums {
        total += n;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_first_word_zero_copy() {
        let owned = String::from("hello rust world");
        assert_eq!(first_word(&owned), "hello");
        assert_eq!(first_word("singleword"), "singleword");
        assert_eq!(first_word(""), "");
    }

    #[test]
    fn test_sum_slice_and_mut_borrow() {
        let data = [10, 20, 30, 40];
        assert_eq!(sum_slice(&data[1..3]), 50);

        let mut msg = String::from("ping");
        append_timestamp(&mut msg, "00:00");
        assert_eq!(msg, "ping @ 00:00");
    }
}
