//! MiniKV 集成测试（从外部调用者视角测试 `rust_playground` 的公共 API）。

use std::thread;
use std::time::Duration;

use rust_playground::{Command, KvError, KvResponse, MiniKv};

#[test]
fn basic_crud_and_overwrite() {
    let kv = MiniKv::new();

    // 空库读取返回 None
    assert_eq!(kv.get("missing"), None);

    // 写入与读取
    kv.set("k1", "v1").unwrap();
    assert_eq!(kv.get("k1").as_deref(), Some("v1"));

    // 覆盖已有键
    kv.set("k1", "v2").unwrap();
    assert_eq!(kv.get("k1").as_deref(), Some("v2"));

    // 删除存在的键返回 true，重复删除返回 false
    assert!(kv.delete("k1"));
    assert!(!kv.delete("k1"));
    assert_eq!(kv.get("k1"), None);

    // 空键返回强类型错误
    assert_eq!(kv.set("", "invalid"), Err(KvError::EmptyKey));

    let stats = kv.stats();
    assert_eq!(stats.active_keys, 0);
    assert_eq!(stats.writes, 2);
    assert_eq!(stats.hits, 2);
    assert_eq!(stats.misses, 2);
    assert_eq!(stats.deletes, 1);
}

#[test]
fn execute_commands_success_and_error_branches() {
    let kv = MiniKv::new();

    // 成功路径（包含大小写不敏感关键字）
    assert_eq!(kv.execute("set lang rust"), Ok(KvResponse::Ok));
    assert_eq!(kv.execute("SET tool cargo"), Ok(KvResponse::Ok));
    assert_eq!(
        kv.execute("get lang"),
        Ok(KvResponse::Value(Some("rust".into())))
    );
    assert_eq!(
        kv.execute("SCAN"),
        Ok(KvResponse::Entries(vec![
            ("lang".into(), "rust".into()),
            ("tool".into(), "cargo".into()),
        ]))
    );
    assert_eq!(kv.execute("DEL tool"), Ok(KvResponse::Deleted(true)));
    assert_eq!(kv.execute("DEL tool"), Ok(KvResponse::Deleted(false)));

    let KvResponse::Stats(stats) = kv.execute("STATS").unwrap() else {
        panic!("STATS 命令应返回 KvResponse::Stats");
    };
    assert_eq!(stats.active_keys, 1);
    assert_eq!(stats.writes, 2);
    assert_eq!(stats.hits, 1);
    assert_eq!(stats.deletes, 1);

    // 错误路径
    assert_eq!(kv.execute("   "), Err(KvError::EmptyCommand));
    assert_eq!(
        kv.execute("FLUSHALL"),
        Err(KvError::UnknownCommand("FLUSHALL".into()))
    );
    assert!(matches!(
        kv.execute("SET only_key"),
        Err(KvError::SyntaxError(_))
    ));
    assert!(matches!(
        kv.execute("GET k extra"),
        Err(KvError::SyntaxError(_))
    ));
    assert!(matches!(
        kv.execute("SET k v EX abc"),
        Err(KvError::InvalidTtl(_))
    ));
    assert!(matches!(
        kv.execute("SET k v EX 0"),
        Err(KvError::InvalidTtl(_))
    ));

    // 公开的 Command::parse 零拷贝 API 校验
    assert_eq!(
        Command::parse("SET a b EX 120"),
        Ok(Command::Set {
            key: "a",
            value: "b",
            ttl_ms: Some(120),
        })
    );
}

#[test]
fn ttl_expiration_and_overwrite_clears_ttl() {
    let kv = MiniKv::new();

    // 通过文本命令写入 30ms TTL
    assert_eq!(kv.execute("SET otp:1 123456 EX 30"), Ok(KvResponse::Ok));
    assert_eq!(kv.get("otp:1").as_deref(), Some("123456"));

    // 写入另一个短 TTL 键，随后用无 TTL 的 set 覆盖，应永久有效
    kv.set_with_ttl("otp:2", "old", Duration::from_millis(25))
        .unwrap();
    kv.set("otp:2", "permanent").unwrap();

    // 再写入一个用于 purge_expired 测试的短 TTL 键
    kv.set_with_ttl("otp:3", "stale", Duration::from_millis(25))
        .unwrap();

    thread::sleep(Duration::from_millis(55));

    // otp:1 已过期
    assert_eq!(kv.get("otp:1"), None);
    // otp:2 被覆盖后清除 TTL，依然可读
    assert_eq!(kv.get("otp:2").as_deref(), Some("permanent"));
    // 删除已过期的键不会计入有效删除
    assert!(!kv.delete("otp:1"));
    // purge_expired 应清理尚未被读取的 otp:3
    assert_eq!(kv.purge_expired(), 1);
    assert_eq!(kv.stats().active_keys, 1);
}

#[test]
fn scan_prefix_filters_expired_and_returns_sorted_keys() {
    let kv = MiniKv::new();
    kv.set("user:03", "Charlie").unwrap();
    kv.set("user:01", "Alice").unwrap();
    kv.set("user:02", "Bob").unwrap();
    kv.set("order:01", "Book").unwrap();
    kv.set_with_ttl("user:expired", "Ghost", Duration::from_millis(20))
        .unwrap();

    thread::sleep(Duration::from_millis(40));

    let users = kv.scan_prefix("user:");
    assert_eq!(
        users,
        vec![
            ("user:01".into(), "Alice".into()),
            ("user:02".into(), "Bob".into()),
            ("user:03".into(), "Charlie".into()),
        ]
    );

    // 空前缀扫描返回全部未过期键且按字典序排序
    let all = kv.scan_prefix("");
    assert_eq!(all.len(), 4);
    assert_eq!(all[0].0, "order:01");
    assert_eq!(all[3].0, "user:03");
}

#[test]
fn concurrent_multithreaded_reads_and_writes_are_consistent() {
    let kv = MiniKv::new();
    let writer_threads = 8usize;
    let items_per_thread = 100usize;

    // 1. 使用 std::thread::scope 并发写入互不冲突的键集合，同时穿插并发读/扫描
    thread::scope(|s| {
        for tid in 0..writer_threads {
            let db = kv.clone();
            s.spawn(move || {
                for i in 0..items_per_thread {
                    let key = format!("t{tid}:k{i:03}");
                    let val = format!("v_{tid}_{i}");
                    db.set(key, val).unwrap();
                }
            });
        }

        for tid in 0..4 {
            let db = &kv;
            s.spawn(move || {
                for i in 0..50 {
                    let _ = db.get(&format!("t{tid}:k{i:03}"));
                }
                let _ = db.scan_prefix(&format!("t{tid}:"));
            });
        }
    });

    // 2. 验证所有写入数据完整无丢失且值精确一致
    let total_expected = writer_threads * items_per_thread;
    let stats = kv.stats();
    assert_eq!(stats.active_keys, total_expected);
    assert_eq!(stats.writes, total_expected as u64);

    for tid in 0..writer_threads {
        let prefix_items = kv.scan_prefix(&format!("t{tid}:"));
        assert_eq!(prefix_items.len(), items_per_thread);
        for (i, (k, v)) in prefix_items.iter().enumerate() {
            assert_eq!(k, &format!("t{tid}:k{i:03}"));
            assert_eq!(v, &format!("v_{tid}_{i}"));
        }
    }

    // 3. 验证通过 clone() 跨 'static 线程（thread::spawn）同样安全共享
    let kv_cloned = kv.clone();
    let handle = thread::spawn(move || kv_cloned.get("t0:k000"));
    assert_eq!(handle.join().unwrap().as_deref(), Some("v_0_0"));
}
