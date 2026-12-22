//! 第 08 章示例：无畏并发（thread::spawn / thread::scope / mpsc / Arc+Mutex+RwLock / Atomic / Send+Sync）
//! 运行方式：`cargo run --example 08_fearless_concurrency`
//! 测试方式：`cargo test --example 08_fearless_concurrency`

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock, mpsc};
use std::thread;

fn main() {
    println!("============================================================");
    println!("🦀 第 08 章：无畏并发 —— 编译期消灭数据竞争");
    println!("============================================================\n");

    demo_spawn_and_join();
    demo_scoped_threads();
    demo_mpsc_message_passing();
    demo_shared_state_arc_mutex_rwlock_atomic();
    demo_send_and_sync_bounds();
}

/// 1. 演示 thread::spawn + move 闭包 + JoinHandle::join()
fn demo_spawn_and_join() {
    println!("--- [1] thread::spawn + move 闭包与 JoinHandle ---");

    let payload = vec![10, 20, 30, 40];

    // 使用 move 将 payload 的所有权转移进新线程，满足 'static 约束
    let handle = thread::spawn(move || {
        let sum: i32 = payload.iter().sum();
        println!("  [子线程] 已接管 payload 并在后台计算总和 = {sum}");
        sum
    });

    // join() 阻塞等待子线程结束并取回返回值
    let result = handle.join().expect("子线程执行不应 panic");
    println!("主线程通过 join() 收到子线程计算结果: {result}\n");
}

/// 2. 演示 std::thread::scope：无需 Arc，子线程直接安全借用父线程栈上数据！
fn demo_scoped_threads() {
    println!("--- [2] 作用域线程 std::thread::scope（零 Arc 借用父栈数据） ---");

    // 这组数据完全位于主线程的栈上（无需 Arc，也无需克隆！）
    let data = [1, 2, 3, 4, 5, 6, 7, 8];
    let (left_half, right_half) = data.split_at(data.len() / 2);

    let total = thread::scope(|s| {
        // 两个子线程分别直接借用主线程栈上的切片！
        let h1 = s.spawn(|| {
            let s1: i32 = left_half.iter().sum();
            println!("  [scope 子线程 1] 直接借用左半切片 {left_half:?} -> 和 = {s1}");
            s1
        });
        let h2 = s.spawn(|| {
            let s2: i32 = right_half.iter().sum();
            println!("  [scope 子线程 2] 直接借用右半切片 {right_half:?} -> 和 = {s2}");
            s2
        });

        h1.join().unwrap() + h2.join().unwrap()
    }); // scope 在此保证所有子线程已结束，因此绝不会产生悬垂引用！

    println!("scope 结束后主线程原数据完好无损: {data:?}, 并行汇总总和 = {total}");

    // 使用封装好的作用域并行分段求和函数计算 1..=100 的总和
    let range_data: Vec<i64> = (1..=100).collect();
    println!(
        "parallel_sum(&[1..=100], 4 线程) = {}\n",
        parallel_sum(&range_data, 4)
    );
}

/// 3. 演示消息传递并发：mpsc 多生产者单消费者通道 + 发送即移交所有权
fn demo_mpsc_message_passing() {
    println!("--- [3] 消息传递并发：mpsc::channel（多生产者、所有权移交） ---");

    let (tx, rx) = mpsc::channel::<String>();

    // 启动 3 个生产者线程，各自持有一份 tx.clone()
    let mut producers = Vec::new();
    for worker_id in 1..=3 {
        let tx_worker = tx.clone();
        producers.push(thread::spawn(move || {
            for seq in 1..=2 {
                let msg = format!("worker-{worker_id} 的第 {seq} 条任务报告");
                tx_worker.send(msg).expect("接收端尚存活");

                // 🧪 [动手实验 1]：send() 已把 msg 的所有权移入通道！
                // 取消下一行注释，看编译器如何用 E0382 防止发送端继续读取/篡改已发消息：
                // println!("试图访问已发送的 msg: {msg}");
            }
        }));
    }

    // 关键一步：必须手动丢弃主线程手里最初的 tx 原件，
    // 否则即使 3 个子线程全部结束，通道也不会关闭，下方 for 循环会一直阻塞等待！
    drop(tx);

    // rx 实现 Iterator，自动接收消息直到所有发送端全部关闭
    let mut received = Vec::new();
    for msg in rx {
        println!("  [消费者] 收到 -> {msg}");
        received.push(msg);
    }

    for h in producers {
        h.join().unwrap();
    }
    println!("通道优雅关闭，共收到 {} 条消息\n", received.len());
}

/// 4. 演示共享状态并发：Arc<Mutex<T>>、Arc<RwLock<T>> 与无锁原子计数 AtomicUsize
fn demo_shared_state_arc_mutex_rwlock_atomic() {
    println!("--- [4] 共享状态并发：Arc + Mutex / RwLock 与 AtomicUsize ---");

    // (a) Arc<Mutex<T>>：锁直接包裹数据，不加锁连数据的引用都拿不到！
    let shared_counter = Arc::new(Mutex::new(0_usize));
    let mut handles = Vec::new();

    for _ in 0..4 {
        let counter_ref = Arc::clone(&shared_counter);
        handles.push(thread::spawn(move || {
            for _ in 0..250 {
                // 获取 MutexGuard，离开当前循环体作用域时自动 Drop 解锁（RAII）
                let mut num = counter_ref.lock().unwrap();
                *num += 1;
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    println!(
        "Arc<Mutex<usize>> 4 线程 × 250 次并发累加结果 = {} (精确无数据竞争)",
        *shared_counter.lock().unwrap()
    );

    // (b) Arc<RwLock<T>>：读多写少场景（多读者并发读，写者独占修改）
    let config_cache = Arc::new(RwLock::new(String::from("v1:default")));
    thread::scope(|s| {
        // 先由一个写线程更新配置
        s.spawn(|| {
            let mut w = config_cache.write().unwrap();
            *w = String::from("v2:production");
        })
        .join()
        .unwrap();

        // 再由多个读线程同时持有读锁并发读取
        for reader_id in 1..=3 {
            let cache = Arc::clone(&config_cache);
            s.spawn(move || {
                let r = cache.read().unwrap();
                println!("  [RwLock 读者 {reader_id}] 并发读到配置: \"{}\"", *r);
            });
        }
    });

    // (c) AtomicUsize：高频轻量级无锁计数器（无需操作系统互斥锁）
    let request_count = AtomicUsize::new(0);
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..1000 {
                    request_count.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    println!(
        "AtomicUsize 无锁原子计数 4 线程 × 1000 次结果 = {}\n",
        request_count.load(Ordering::SeqCst)
    );
}

/// 编译期静态断言辅助函数：只接受满足 Send + Sync 的类型
fn assert_send_sync<T: Send + Sync>() {}

/// 5. 揭秘并发安全基石：Send 与 Sync 标记 Trait
fn demo_send_and_sync_bounds() {
    println!("--- [5] 并发安全基石：Send 与 Sync 编译期防线 ---");

    // 以下类型全部在编译期证明满足 Send + Sync（零运行时开销！）
    assert_send_sync::<i32>();
    assert_send_sync::<String>();
    assert_send_sync::<Arc<Mutex<Vec<u8>>>>();
    assert_send_sync::<AtomicUsize>();
    println!("编译期静态验证通过: i32, String, Arc<Mutex<Vec<u8>>>, AtomicUsize 均满足 Send + Sync！");

    // 🧪 [动手实验 2]：Rc<T> 的引用计数是非原子的（!Send），严禁跨线程传递！
    // 取消下面三行注释，观察 E0277 (`Rc<String>` cannot be sent between threads safely)：
    // let rc_data = std::rc::Rc::new(String::from("single-thread only"));
    // let rc_clone = std::rc::Rc::clone(&rc_data);
    // thread::spawn(move || println!("{rc_clone}")).join().unwrap();

    // 🧪 [动手实验 3]：RefCell<T> 是 Send 但不是 Sync（!Sync），严禁多线程共享引用 &RefCell！
    // 取消下面三行注释，观察 E0277 (`RefCell<i32>` cannot be shared between threads safely)：
    // let cell = std::cell::RefCell::new(0);
    // thread::scope(|s| {
    //     s.spawn(|| *cell.borrow_mut() += 1);
    // });
}

/// 供单元测试调用的并行分段求和函数（展示 thread::scope 实战封装）
fn parallel_sum(nums: &[i64], chunks: usize) -> i64 {
    if nums.is_empty() {
        return 0;
    }
    let chunk_size = (nums.len() / chunks.max(1)).max(1);
    thread::scope(|s| {
        let handles: Vec<_> = nums
            .chunks(chunk_size)
            .map(|slice| s.spawn(move || slice.iter().sum::<i64>()))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scoped_parallel_sum() {
        let data: Vec<i64> = (1..=1000).collect();
        assert_eq!(parallel_sum(&data, 4), 500_500);
        assert_eq!(parallel_sum(&[], 4), 0);
    }

    #[test]
    fn test_mpsc_multi_producer_aggregation() {
        let (tx, rx) = mpsc::channel();
        for i in 1..=5_i32 {
            let tx_i = tx.clone();
            thread::spawn(move || {
                tx_i.send(i * i).unwrap();
            });
        }
        drop(tx);

        let sum: i32 = rx.into_iter().sum();
        assert_eq!(sum, 1 + 4 + 9 + 16 + 25);
    }

    #[test]
    fn test_arc_mutex_and_atomic_consistency() {
        let mutex_total = Arc::new(Mutex::new(0_usize));
        let atomic_total = Arc::new(AtomicUsize::new(0));

        let mut handles = Vec::new();
        for _ in 0..8 {
            let m = Arc::clone(&mutex_total);
            let a = Arc::clone(&atomic_total);
            handles.push(thread::spawn(move || {
                for _ in 0..500 {
                    *m.lock().unwrap() += 1;
                    a.fetch_add(1, Ordering::Relaxed);
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }

        assert_eq!(*mutex_total.lock().unwrap(), 4000);
        assert_eq!(atomic_total.load(Ordering::SeqCst), 4000);
    }
}
