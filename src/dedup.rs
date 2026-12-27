//! 重複除去。C# DuplicateRemover / UserquakeDuplicateRemover に対応。
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use crate::packet::Packet;

type DedupInner = (VecDeque<Vec<u8>>, std::collections::HashSet<Vec<u8>>);

pub struct DuplicateRemover {
    inner: Mutex<DedupInner>,
    capacity: usize,
}
impl Default for DuplicateRemover {
    fn default() -> Self {
        Self::new(10000)
    }
}
impl DuplicateRemover {
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Mutex::new((VecDeque::new(), Default::default())),
            capacity,
        }
    }
    pub fn is_duplicate(&self, packet: &Packet) -> bool {
        let mut key = format!("{}:", packet.code).into_bytes();
        for (i, d) in packet.data.iter().enumerate() {
            if i > 0 {
                key.push(b':');
            }
            key.extend_from_slice(d);
        }
        let mut g = self.inner.lock().unwrap();
        if g.1.contains(&key) {
            return true;
        }
        if g.0.len() >= self.capacity {
            if let Some(old) = g.0.pop_front() {
                g.1.remove(&old);
            }
        }
        g.1.insert(key.clone());
        g.0.push_back(key);
        false
    }
}

/// 同一公開鍵の地震感知情報は300秒に1回まで
pub struct UserquakeDuplicateRemover {
    inner: Mutex<HashMap<String, i64>>,
}
impl Default for UserquakeDuplicateRemover {
    fn default() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }
}
impl UserquakeDuplicateRemover {
    pub fn is_duplicate(&self, public_key: &str, now_naive: i64) -> bool {
        let mut g = self.inner.lock().unwrap();
        match g.get(public_key) {
            Some(&t) if now_naive - t < 300 => true,
            _ => {
                g.insert(public_key.to_string(), now_naive);
                if g.len() > 4096 {
                    g.retain(|_, &mut t| now_naive - t < 300);
                }
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_packet() {
        let d = DuplicateRemover::new(2);
        let p = Packet::from_strs(551, 1, &["a", "b"]);
        assert!(!d.is_duplicate(&p));
        assert!(d.is_duplicate(&p));
        // hopが違っても重複 (C#仕様)
        let p2 = Packet::from_strs(551, 5, &["a", "b"]);
        assert!(d.is_duplicate(&p2));
    }
    #[test]
    fn userquake_interval() {
        let d = UserquakeDuplicateRemover::default();
        assert!(!d.is_duplicate("key", 1000));
        assert!(d.is_duplicate("key", 1100));
        assert!(!d.is_duplicate("key", 1300));
    }
}
