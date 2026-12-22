//! 第 01 章示例：基础语法、类型系统与表达式哲学
//! 运行方式：`cargo run --example 01_basics`
//! 测试方式：`cargo test --example 01_basics`

use std::mem::size_of;

/// 常量必须显式标注类型，可在全局或局部定义，编译期确定
const DEFAULT_MAX_RETRIES: u32 = 3;

fn main() {
    println!("============================================================");
    println!("🦀 第 01 章：基础语法、类型系统与表达式哲学");
    println!("============================================================\n");

    demo_variables_and_shadowing();
    demo_scalar_and_compound_types();
    demo_expressions_and_control_flow();
}

/// 1. 演示不可变绑定、可变变量与变量遮蔽 (Shadowing)
fn demo_variables_and_shadowing() {
    println!("--- [1] 变量绑定、可变性与遮蔽 ---");

    let retries_limit = DEFAULT_MAX_RETRIES;
    println!("默认不可变常量配置 DEFAULT_MAX_RETRIES = {retries_limit}");

    // 🧪 [动手实验 1]：取消下面这行注释，体验 E0384 对不可变变量二次赋值的报错
    // retries_limit = 5;

    // 显式声明可变变量
    let mut counter = 0;
    counter += 1;
    counter += 2;
    println!("可变变量 counter 修改后 = {counter}");

    // 变量遮蔽 (Shadowing)：复用好名字，顺滑完成类型转换，且转换后依然不可变！
    let payload = "   1024   ";
    let payload = payload.trim();
    let payload: usize = payload.parse().expect("解析数字失败");
    println!("遮蔽转换后的 payload (usize) = {payload} bytes\n");
}

/// 2. 演示标量类型、显式溢出处理、元组与栈上定长数组
fn demo_scalar_and_compound_types() {
    println!("--- [2] 静态强类型：标量、安全溢出、元组与数组 ---");

    // 数字字面量支持下划线分隔可读性，也支持类型后缀
    let distance: f64 = 384_400.5;
    let byte_flag: u8 = 0b1010_1100;
    let rust_mascot: char = '🦀';

    println!(
        "distance = {distance} km, byte_flag = 0x{byte_flag:02X}, char = '{rust_mascot}' (占 {} 字节)",
        size_of::<char>()
    );

    // 显式安全的整数溢出处理 API
    let max_u8: u8 = 250;
    println!(
        "安全溢出处理: 250_u8.checked_add(10) = {:?}, saturating_add(10) = {}, wrapping_add(10) = {}",
        max_u8.checked_add(10),
        max_u8.saturating_add(10),
        max_u8.wrapping_add(10)
    );

    // 元组 (Tuple)：异构定长组合 + 解构
    let server_endpoint: (&str, u16, bool) = ("127.0.0.1", 8080, true);
    let (host, port, tls_enabled) = server_endpoint;
    println!(
        "元组解构: host={host}, port={port}, tls={tls_enabled} (下标访问 port={})",
        server_endpoint.1
    );

    // 单元类型 ()：0 字节大小
    println!("单元类型 () 占用内存大小: {} 字节", size_of::<()>());

    // 定长数组 [T; N]：栈上连续内存
    let primes: [u32; 5] = [2, 3, 5, 7, 11];
    let zeros = [0_i32; 4]; // 快速初始化 4 个 0
    println!("定长数组 primes = {primes:?}, zeros = {zeros:?}\n");
}

/// 3. 演示表达式哲学与控制流（块表达式、if 表达式、loop 返回值与循环标签）
fn demo_expressions_and_control_flow() {
    println!("--- [3] 万物皆表达式与控制流 ---");

    // 代码块本身是一个表达式，尾行无分号即产出值
    let final_price = {
        let raw_price = 200.0;
        let discount = 0.85;
        raw_price * discount // 无分号 -> 返回值赋给 final_price
    };

    // if 是表达式，可直接用于赋值
    let tier = if final_price >= 150.0 {
        "黄金订单"
    } else {
        "普通订单"
    };
    println!("块表达式计算价格 = {final_price:.2}, if 表达式评级 = {tier}");

    // loop 可以通过 break 返回计算结果
    let mut attempt = 0;
    let first_power_over_100 = loop {
        attempt += 1;
        let val = 1 << attempt; // 2 的 attempt 次方
        if val > 100 {
            break val;
        }
    };
    println!("loop 表达式返回值: 2^{attempt} = {first_power_over_100}");

    // 嵌套循环标签 ('search)：直接从内层循环精准跳出外层循环
    let matrix = [[1, 4, 7], [2, 9, 8], [3, 6, 5]];
    let target = 9;
    let mut found_pos = None;

    'search: for (r, row) in matrix.iter().enumerate() {
        for (c, &cell) in row.iter().enumerate() {
            if cell == target {
                found_pos = Some((r, c));
                break 'search;
            }
        }
    }
    println!("使用循环标签 'search 在矩阵中找到 {target} 的坐标: {found_pos:?}");

    println!(
        "函数尾部表达式返回演示: hypot_squared(3, 4) = {}",
        hypot_squared(3, 4)
    );
}

/// 计算直角三角形斜边平方：演示显式参数类型与尾部无分号隐式返回
fn hypot_squared(a: i32, b: i32) -> i32 {
    // 🧪 [动手实验 2]：在下一行末尾加上分号 `;`，体验 E0308 (expected i32, found ())
    a * a + b * b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hypot_squared() {
        assert_eq!(hypot_squared(3, 4), 25);
        assert_eq!(hypot_squared(5, 12), 169);
    }

    #[test]
    fn test_safe_overflow_arithmetic() {
        assert_eq!(250_u8.checked_add(10), None);
        assert_eq!(250_u8.checked_add(5), Some(255));
        assert_eq!(250_u8.saturating_add(10), 255);
    }
}
