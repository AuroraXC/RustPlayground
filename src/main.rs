//! MiniKV 综合实战演示程序（运行命令：`cargo run`）。
//!
//! 注意：二进制 crate (`src/main.rs`) 通过包名 `rust_playground::...` 导入同包内的库 crate，
//! 而非再次使用 `mod store;` 重复编译子模块。

use std::thread;
use std::time::Duration;

use rust_playground::MiniKv;

fn main() {
    println!("============================================================");
    println!("  MiniKV —— Rust 2024 零依赖内存键值存储引擎综合实战演示");
    println!("============================================================\n");

    let kv = MiniKv::new();

    // ------------------------------------------------------------------
    // 阶段 1：零拷贝文本命令执行与错误优雅拦截
    // ------------------------------------------------------------------
    println!("【阶段 1】文本命令执行与强类型错误拦截");
    let script = [
        "SET user:1002 Bob",
        "SET user:1001 Alice",
        "SET config:theme dark",
        "GET user:1001",
        "SCAN user:",
        "DEL user:1002",
        "GET user:1002",
        // 以下三条演示非法命令不会崩溃，而是返回清晰的 KvError
        "PING",
        "SET missing_value",
        "SET cache:k v EX not_a_number",
    ];

    for raw in script {
        match kv.execute(raw) {
            Ok(resp) => {
                let formatted = resp.to_string().replace('\n', &format!("\n{:>40}", ""));
                println!("  > {raw:<32} => {formatted}");
            }
            Err(err) => println!("  > {raw:<32} => [ERROR] {err}"),
        }
    }

    // ------------------------------------------------------------------
    // 阶段 2：TTL 过期策略演示（惰性回收 + 主动清理）
    // ------------------------------------------------------------------
    println!("\n【阶段 2】TTL 过期自动失效演示");
    let otp_cmd = "SET session:otp 884210 EX 35";
    println!("  > {otp_cmd} => {}", kv.execute(otp_cmd).unwrap());
    println!(
        "  > 立即读取 GET session:otp       => {}",
        kv.execute("GET session:otp").unwrap()
    );

    // 额外写入一个短 TTL 键用于演示 purge_expired 主动回收
    kv.set_with_ttl("cache:tmp", "ephemeral", Duration::from_millis(35))
        .unwrap();

    thread::sleep(Duration::from_millis(55));
    println!("  ... 等待 55ms 后 ...");
    println!(
        "  > 再次读取 GET session:otp       => {} (触发惰性回收)",
        kv.execute("GET session:otp").unwrap()
    );
    let purged = kv.purge_expired();
    println!("  > 主动清理 purge_expired()       => 回收 {purged} 个过期键");

    // ------------------------------------------------------------------
    // 阶段 3：std::thread::scope 多线程并发读写
    // ------------------------------------------------------------------
    println!("\n【阶段 3】std::thread::scope 多线程并发读写");
    let writer_count = 4usize;
    let keys_per_writer = 25usize;
    let reader_count = 4usize;

    let mut total_scan_hits = 0usize;
    thread::scope(|s| {
        // 启动 4 个写线程：直接共享 `&kv`（也可 `.clone()` 跨 `'static` 线程移动）
        for worker_id in 0..writer_count {
            let db = kv.clone();
            s.spawn(move || {
                for seq in 0..keys_per_writer {
                    let key = format!("metric:w{worker_id}:{seq:02}");
                    let val = format!("val_{worker_id}_{seq}");
                    db.set(key, val).expect("并发写入不应失败");
                }
            });
        }

        // 启动 4 个读线程：在写入进行的同时并发执行读取与前缀扫描
        let reader_handles: Vec<_> = (0..reader_count)
            .map(|reader_id| {
                let db = &kv;
                s.spawn(move || {
                    let mut observed = 0usize;
                    for seq in 0..keys_per_writer {
                        let key = format!("metric:w{reader_id}:{seq:02}");
                        if db.get(&key).is_some() {
                            observed += 1;
                        }
                    }
                    observed + db.scan_prefix("metric:").len()
                })
            })
            .collect();

        for handle in reader_handles {
            total_scan_hits += handle.join().expect("读线程正常结束");
        }
    });

    let metric_entries = kv.scan_prefix("metric:");
    println!(
        "  > 并发写入完成：{writer_count} 线程 × {keys_per_writer} 条 = {} 个 metric 键",
        metric_entries.len()
    );
    println!("  > 并发读线程累计观测记录数：{total_scan_hits}");

    // ------------------------------------------------------------------
    // 阶段 4：最终统计报告
    // ------------------------------------------------------------------
    println!("\n【阶段 4】最终引擎统计报告 (STATS)");
    println!("  > STATS => {}", kv.execute("STATS").unwrap());
}
