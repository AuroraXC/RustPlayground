//! 并发安全内存键值存储引擎（对应第 04、06、07、08 章）。
//!
//! [`MiniKv`] 内部通过 [`Arc`] 共享状态句柄：
//! - 读写并发使用 [`RwLock<HashMap<String, Entry>>`]（读多写少场景允许多个读者并行）；
//! - 运行时指标使用无锁的 [`AtomicU64`] 原子计数器（低开销且线程安全）；
//! - 过期键采用“读取时惰性清理（Lazy Eviction）+ 主动批量清理 [`MiniKv::purge_expired`]”双策略。

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

use crate::command::Command;
use crate::error::{KvError, validate_key};

/// 内部单条存储记录（私有类型，不向外部暴露存储布局）。
#[derive(Debug, Clone)]
struct Entry {
    value: String,
    expires_at: Option<Instant>,
}

impl Entry {
    fn is_expired(&self, now: Instant) -> bool {
        self.expires_at.is_some_and(|deadline| now >= deadline)
    }
}

/// 引擎运行时统计快照。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KvStats {
    /// 当前未过期的有效键数量。
    pub active_keys: usize,
    /// `GET` 命中次数。
    pub hits: u64,
    /// `GET` 未命中次数（包含键不存在与已过期）。
    pub misses: u64,
    /// 写入成功次数（`SET`）。
    pub writes: u64,
    /// 成功删除有效键的次数（`DEL`）。
    pub deletes: u64,
}

impl fmt::Display for KvStats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "active_keys={}, hits={}, misses={}, writes={}, deletes={}",
            self.active_keys, self.hits, self.misses, self.writes, self.deletes
        )
    }
}

/// 文本命令执行后的结构化响应。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KvResponse {
    /// 写入命令执行成功。
    Ok,
    /// 查询命令返回结果（`None` 表示键不存在或已过期）。
    Value(Option<String>),
    /// 删除命令返回结果（`true` 表示确实删除了一个有效键）。
    Deleted(bool),
    /// 前缀扫描返回的有序 `(key, value)` 列表。
    Entries(Vec<(String, String)>),
    /// 引擎统计信息快照。
    Stats(KvStats),
}

impl fmt::Display for KvResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ok => write!(f, "OK"),
            Self::Value(Some(v)) => write!(f, "{v}"),
            Self::Value(None) => write!(f, "(nil)"),
            Self::Deleted(true) => write!(f, "(deleted: 1)"),
            Self::Deleted(false) => write!(f, "(deleted: 0)"),
            Self::Entries(entries) => {
                if entries.is_empty() {
                    write!(f, "(empty)")
                } else {
                    for (idx, (k, v)) in entries.iter().enumerate() {
                        if idx > 0 {
                            writeln!(f)?;
                        }
                        write!(f, "{k} => {v}")?;
                    }
                    Ok(())
                }
            }
            Self::Stats(stats) => write!(f, "{stats}"),
        }
    }
}

struct Inner {
    data: RwLock<HashMap<String, Entry>>,
    hits: AtomicU64,
    misses: AtomicU64,
    writes: AtomicU64,
    deletes: AtomicU64,
}

/// 线程安全的内存键值存储引擎句柄。
///
/// 对 [`MiniKv`] 调用 `.clone()` 只会增加内部 [`Arc`] 的引用计数，不会拷贝底层数据，
/// 因此可以低成本地传递到多个线程中并发共享。
#[derive(Clone)]
pub struct MiniKv {
    inner: Arc<Inner>,
}

impl Default for MiniKv {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for MiniKv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MiniKv")
            .field("stats", &self.stats())
            .finish()
    }
}

impl MiniKv {
    /// 创建一个空的 [`MiniKv`] 实例。
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                data: RwLock::new(HashMap::new()),
                hits: AtomicU64::new(0),
                misses: AtomicU64::new(0),
                writes: AtomicU64::new(0),
                deletes: AtomicU64::new(0),
            }),
        }
    }

    /// 写入永不过期的键值对（若键已存在则覆盖其值并清除原有 TTL）。
    pub fn set(&self, key: impl Into<String>, value: impl Into<String>) -> Result<(), KvError> {
        let key = key.into();
        validate_key(&key)?;

        let mut map = self.write_map();
        map.insert(
            key,
            Entry {
                value: value.into(),
                expires_at: None,
            },
        );
        self.inner.writes.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// 写入带 TTL 过期时间的键值对。
    pub fn set_with_ttl(
        &self,
        key: impl Into<String>,
        value: impl Into<String>,
        ttl: Duration,
    ) -> Result<(), KvError> {
        let key = key.into();
        validate_key(&key)?;
        if ttl.is_zero() {
            return Err(KvError::InvalidTtl("TTL 必须大于 0".into()));
        }

        let deadline = Instant::now()
            .checked_add(ttl)
            .ok_or_else(|| KvError::InvalidTtl("TTL 过大导致时间戳溢出".into()))?;

        let mut map = self.write_map();
        map.insert(
            key,
            Entry {
                value: value.into(),
                expires_at: Some(deadline),
            },
        );
        self.inner.writes.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// 读取指定键的值；若键不存在或已过期则返回 `None`。
    ///
    /// 当在读锁中发现条目已过期时，会先释放读锁，再获取写锁执行**双检惰性清理**
    /// （防止读锁升级死锁，同时避免误删并发写入的新值）。
    pub fn get(&self, key: &str) -> Option<String> {
        let now = Instant::now();
        let needs_cleanup = {
            let map = self.read_map();
            match map.get(key) {
                Some(entry) if !entry.is_expired(now) => {
                    self.inner.hits.fetch_add(1, Ordering::Relaxed);
                    return Some(entry.value.clone());
                }
                Some(_) => true,
                None => false,
            }
        }; // 读锁在此处释放，避免与下面的写锁产生死锁

        if needs_cleanup {
            let mut map = self.write_map();
            let recheck_now = Instant::now();
            if map.get(key).is_some_and(|e| e.is_expired(recheck_now)) {
                map.remove(key);
            }
        }

        self.inner.misses.fetch_add(1, Ordering::Relaxed);
        None
    }

    /// 删除指定键；仅当键存在且尚未过期时返回 `true`。
    pub fn delete(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut map = self.write_map();
        match map.remove(key) {
            Some(entry) if !entry.is_expired(now) => {
                self.inner.deletes.fetch_add(1, Ordering::Relaxed);
                true
            }
            _ => false,
        }
    }

    /// 扫描所有以 `prefix` 开头且未过期的键值对，并按键字典序升序返回。
    ///
    /// 当 `prefix` 为空字符串 `""` 时，返回全部未过期的键值对。
    ///
    /// # 示例
    ///
    /// ```
    /// use rust_playground::MiniKv;
    ///
    /// let kv = MiniKv::new();
    /// kv.set("user:2", "Bob").unwrap();
    /// kv.set("user:1", "Alice").unwrap();
    /// kv.set("app:ver", "1.0").unwrap();
    ///
    /// let users = kv.scan_prefix("user:");
    /// assert_eq!(
    ///     users,
    ///     vec![
    ///         ("user:1".to_string(), "Alice".to_string()),
    ///         ("user:2".to_string(), "Bob".to_string()),
    ///     ]
    /// );
    /// ```
    pub fn scan_prefix(&self, prefix: &str) -> Vec<(String, String)> {
        let now = Instant::now();
        let map = self.read_map();

        let mut results: Vec<(String, String)> = map
            .iter()
            .filter_map(|(k, entry)| {
                if k.starts_with(prefix) && !entry.is_expired(now) {
                    Some((k.clone(), entry.value.clone()))
                } else {
                    None
                }
            })
            .collect();

        results.sort_by(|(ka, _), (kb, _)| ka.cmp(kb));
        results
    }

    /// 主动清理所有已过期条目，返回本次回收的键数量。
    pub fn purge_expired(&self) -> usize {
        let now = Instant::now();
        let mut map = self.write_map();
        let before = map.len();
        map.retain(|_, entry| !entry.is_expired(now));
        before - map.len()
    }

    /// 获取当前引擎的运行时统计信息快照。
    pub fn stats(&self) -> KvStats {
        let now = Instant::now();
        let active_keys = {
            let map = self.read_map();
            map.values().filter(|entry| !entry.is_expired(now)).count()
        };

        KvStats {
            active_keys,
            hits: self.inner.hits.load(Ordering::Relaxed),
            misses: self.inner.misses.load(Ordering::Relaxed),
            writes: self.inner.writes.load(Ordering::Relaxed),
            deletes: self.inner.deletes.load(Ordering::Relaxed),
        }
    }

    /// 解析并执行一条文本命令（串联零拷贝解析与并发存储引擎）。
    pub fn execute(&self, raw_cmd: &str) -> Result<KvResponse, KvError> {
        let cmd = Command::parse(raw_cmd)?;
        match cmd {
            Command::Set {
                key,
                value,
                ttl_ms: None,
            } => {
                self.set(key, value)?;
                Ok(KvResponse::Ok)
            }
            Command::Set {
                key,
                value,
                ttl_ms: Some(ms),
            } => {
                self.set_with_ttl(key, value, Duration::from_millis(ms))?;
                Ok(KvResponse::Ok)
            }
            Command::Get { key } => Ok(KvResponse::Value(self.get(key))),
            Command::Del { key } => Ok(KvResponse::Deleted(self.delete(key))),
            Command::Scan { prefix } => Ok(KvResponse::Entries(self.scan_prefix(prefix))),
            Command::Stats => Ok(KvResponse::Stats(self.stats())),
        }
    }

    fn read_map(&self) -> RwLockReadGuard<'_, HashMap<String, Entry>> {
        self.inner
            .data
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write_map(&self) -> RwLockWriteGuard<'_, HashMap<String, Entry>> {
        self.inner
            .data
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    #[test]
    fn empty_key_is_rejected() {
        let kv = MiniKv::new();
        assert_eq!(kv.set("", "val"), Err(KvError::EmptyKey));
        assert_eq!(
            kv.set_with_ttl("", "val", Duration::from_millis(10)),
            Err(KvError::EmptyKey)
        );
    }

    #[test]
    fn zero_ttl_is_rejected() {
        let kv = MiniKv::new();
        assert!(matches!(
            kv.set_with_ttl("k", "v", Duration::ZERO),
            Err(KvError::InvalidTtl(_))
        ));
    }

    #[test]
    fn lazy_eviction_removes_expired_entry_from_inner_map() {
        let kv = MiniKv::new();
        kv.set_with_ttl("ephemeral", "temp", Duration::from_millis(20))
            .unwrap();
        assert_eq!(kv.get("ephemeral").as_deref(), Some("temp"));

        thread::sleep(Duration::from_millis(35));
        assert_eq!(kv.get("ephemeral"), None);

        // 验证内部 HashMap 确实已被惰性回收
        assert!(kv.read_map().is_empty());
    }

    #[test]
    fn purge_expired_reclaims_only_stale_entries() {
        let kv = MiniKv::new();
        kv.set("permanent", "stay").unwrap();
        kv.set_with_ttl("short:1", "bye", Duration::from_millis(20))
            .unwrap();
        kv.set_with_ttl("short:2", "bye", Duration::from_millis(20))
            .unwrap();

        thread::sleep(Duration::from_millis(35));
        let purged = kv.purge_expired();
        assert_eq!(purged, 2);
        assert_eq!(kv.read_map().len(), 1);
        assert_eq!(kv.get("permanent").as_deref(), Some("stay"));
    }

    #[test]
    fn response_display_formats_cleanly() {
        assert_eq!(KvResponse::Ok.to_string(), "OK");
        assert_eq!(KvResponse::Value(None).to_string(), "(nil)");
        assert_eq!(KvResponse::Value(Some("hi".into())).to_string(), "hi");
        assert_eq!(KvResponse::Deleted(true).to_string(), "(deleted: 1)");
        assert_eq!(KvResponse::Entries(vec![]).to_string(), "(empty)");
    }
}
