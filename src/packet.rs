//! EPSP パケット: `CODE HOP DATA1:DATA2:...` (CRLF終端, Shift_JIS)
//! C# Client/Common/Net/Packet.cs に対応。データ部はバイト列のまま保持し、
//! 中継時に再エンコードで壊れないようにする。

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub code: i32,
    pub hop: i32,
    pub data: Vec<Vec<u8>>,
}

impl Packet {
    pub fn new(code: i32, hop: i32, data: Vec<Vec<u8>>) -> Self {
        Self { code, hop, data }
    }
    pub fn simple(code: i32) -> Self {
        Self::new(code, 1, Vec::new())
    }
    pub fn from_strs(code: i32, hop: i32, data: &[&str]) -> Self {
        Self::new(code, hop, data.iter().map(|s| encode_sjis(s)).collect())
    }

    pub fn parse(line: &[u8]) -> Option<Packet> {
        let line: Vec<u8> = line
            .iter()
            .copied()
            .filter(|b| *b != b'\r' && *b != b'\n')
            .collect();
        // 空白で最大3分割
        let mut parts: Vec<&[u8]> = Vec::new();
        let mut start = 0;
        for i in 0..line.len() {
            if line[i] == b' ' && parts.len() < 2 {
                parts.push(&line[start..i]);
                start = i + 1;
            }
        }
        parts.push(&line[start..]);
        if parts.is_empty() || parts.len() >= 4 {
            return None;
        }
        let code: i32 = std::str::from_utf8(parts[0]).ok()?.parse().ok()?;
        let mut hop = -1;
        let mut data = Vec::new();
        if parts.len() >= 2 {
            hop = std::str::from_utf8(parts[1]).ok()?.parse().ok()?;
        }
        if parts.len() == 3 {
            data = parts[2].split(|b| *b == b':').map(|s| s.to_vec()).collect();
        }
        Some(Packet { code, hop, data })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = format!("{:03} {}", self.code, self.hop).into_bytes();
        if !self.data.is_empty() {
            out.push(b' ');
            for (i, d) in self.data.iter().enumerate() {
                if i > 0 {
                    out.push(b':');
                }
                out.extend_from_slice(d);
            }
        }
        out
    }

    pub fn data_str(&self, idx: usize) -> Option<String> {
        self.data.get(idx).map(|d| decode_sjis(d))
    }
}

pub fn decode_sjis(bytes: &[u8]) -> String {
    encoding_rs::SHIFT_JIS.decode(bytes).0.into_owned()
}
pub fn encode_sjis(s: &str) -> Vec<u8> {
    encoding_rs::SHIFT_JIS.encode(s).0.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_and_format() {
        let p = Packet::parse(b"551 3 abc:def:ghi").unwrap();
        assert_eq!(p.code, 551);
        assert_eq!(p.hop, 3);
        assert_eq!(p.data.len(), 3);
        assert_eq!(p.to_bytes(), b"551 3 abc:def:ghi");
    }
    #[test]
    fn parse_no_data() {
        let p = Packet::parse(b"611 1").unwrap();
        assert!(p.data.is_empty());
        assert_eq!(p.to_bytes(), b"611 1");
    }
    #[test]
    fn parse_invalid() {
        assert!(Packet::parse(b"abc 1 x").is_none());
        assert!(Packet::parse(b"551 x y").is_none());
    }
    #[test]
    fn relay_preserves_data_bytes() {
        // 中継ではhop以外を変更しない。Shift_JISとして不正なバイト列でも
        // 文字列へ変換して再エンコードせず、そのまま保持する。
        let line = b"551 3 expire:sig:\x8b\x7b\x8f\xe9:\xff\xfe\x80";
        let mut p = Packet::parse(line).unwrap();
        p.hop += 1;
        assert_eq!(
            p.to_bytes(),
            b"551 4 expire:sig:\x8b\x7b\x8f\xe9:\xff\xfe\x80"
        );
    }
    #[test]
    fn sjis_roundtrip() {
        let p = Packet::from_strs(552, 1, &["解除"]);
        let q = Packet::parse(&p.to_bytes()).unwrap();
        assert_eq!(q.data_str(0).unwrap(), "解除");
    }
}
