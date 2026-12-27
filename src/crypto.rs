//! PKCS署名/検証。C# PKCSPeerCrypto/Signer.cs・Verifier.cs に対応。
//! 署名対象: expire文字列(ASCII) + MD5(dataのShift_JISバイト列)
//! 署名方式: RSA PKCS#1 v1.5 + SHA1。鍵は PKCS#8 DER の base64。

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use md5::{Digest as _, Md5};
use rsa::pkcs8::{DecodePrivateKey, DecodePublicKey};
use rsa::{Pkcs1v15Sign, RsaPrivateKey, RsaPublicKey};
use sha1::Sha1;

use crate::timeutil;

pub const SERVER_PROOF_KEY: &str = "MIGdMA0GCSqGSIb3DQEBAQUAA4GLADCBhwKBgQC8p/vth2yb/k9x2/PcXKdb6oI3gAbhvr/HPTOwla5tQHB83LXNF4Y+Sv/Mu4Uu0tKWz02FrLgA5cuJZfba9QNULTZLTNUgUXIB0m/dq5Rx17IyCfLQ2XngmfFkfnRdRSK7kGnIXvO2/LOKD50JsTf2vz0RQIdw6cEmdl+Aga7i8QIBEQ==";
pub const PEER_PROOF_KEY: &str = "MIGdMA0GCSqGSIb3DQEBAQUAA4GLADCBhwKBgQDTJKLLO7wjCHz80kpnisqcPDQvA9voNY5QuAA+bOWeqvl4gmPSiylzQZzldS+n/M5p4o1PRS24WAO+kPBHCf4ETAns8M02MFwxH/FlQnbvMfi9zutJkQAu3Hq4293rHz+iCQW/MWYB5IfzFBnWtEdjkhqHsGy6sZMMe+qx/F1rcQIBEQ==";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VerifyResult {
    pub is_expired: bool,
    pub is_valid_signature: bool,
}

fn is_expired(expire: &str, now_naive: i64) -> bool {
    match timeutil::parse_epsp_time(expire) {
        Some(t) => now_naive > t,
        None => true,
    }
}

fn is_valid_signature(data: &[u8], public_key_b64: &str, signature_b64: &str) -> bool {
    let der = match B64.decode(public_key_b64) {
        Ok(d) => d,
        Err(_) => return false,
    };
    let key = match RsaPublicKey::from_public_key_der(&der) {
        Ok(k) => k,
        Err(_) => return false,
    };
    let sig = match B64.decode(signature_b64) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let hashed = Sha1::digest(data);
    key.verify(Pkcs1v15Sign::new::<Sha1>(), &hashed, &sig)
        .is_ok()
}

fn sign_data(expire: &str, data_sjis: &[u8]) -> Vec<u8> {
    let md5 = Md5::digest(data_sjis);
    let mut v = expire.as_bytes().to_vec();
    v.extend_from_slice(&md5);
    v
}

/// サーバ署名データ (551/552/561) の検証。data は Shift_JIS バイト列のまま渡す。
pub fn verify_server_data(
    data_sjis: &[u8],
    expire: &str,
    signature: &str,
    now_naive: i64,
) -> VerifyResult {
    VerifyResult {
        is_expired: is_expired(expire, now_naive),
        is_valid_signature: is_valid_signature(
            &sign_data(expire, data_sjis),
            SERVER_PROOF_KEY,
            signature,
        ),
    }
}

/// 地震感知情報 (555) の検証。鍵署名 (PeerProofKey) とデータ署名の両方。
#[allow(clippy::too_many_arguments)]
pub fn verify_userquake(
    data_sjis: &[u8],
    data_expire: &str,
    data_signature: &str,
    public_key: &str,
    key_signature: &str,
    key_expire: &str,
    now_naive: i64,
) -> VerifyResult {
    // 鍵検証: 公開鍵DER + 鍵有効期限文字列
    let key_result = VerifyResult {
        is_expired: is_expired(key_expire, now_naive),
        is_valid_signature: B64
            .decode(public_key)
            .map(|der| {
                let mut v = der;
                v.extend_from_slice(key_expire.as_bytes());
                is_valid_signature(&v, PEER_PROOF_KEY, key_signature)
            })
            .unwrap_or(false),
    };
    if key_result.is_expired || !key_result.is_valid_signature {
        return key_result;
    }
    VerifyResult {
        is_expired: is_expired(data_expire, now_naive),
        is_valid_signature: is_valid_signature(
            &sign_data(data_expire, data_sjis),
            public_key,
            data_signature,
        ),
    }
}

/// 555 データ署名だけの検証。ローカル疑似サーバでは鍵署名を作れないため分離する。
pub fn verify_userquake_data_signature(
    data_sjis: &[u8],
    data_expire: &str,
    data_signature: &str,
    public_key: &str,
) -> bool {
    is_valid_signature(
        &sign_data(data_expire, data_sjis),
        public_key,
        data_signature,
    )
}

pub struct UserquakeSignResult {
    pub signature: String,
    pub expire: String,
    pub data: String,
}

/// 地震感知情報への署名 (送信は Phase 1 では行わないが、APIとして実装)。
pub fn sign_userquake(
    peer_id: i32,
    private_key_b64: &str,
    area_code: &str,
    now_naive: i64,
) -> Option<UserquakeSignResult> {
    let expire = timeutil::format_epsp_time(now_naive + 60);
    let unique = format!("{:05}{}", peer_id, unique_suffix(now_naive));
    let data = format!("{},{}", unique, area_code);
    let der = B64.decode(private_key_b64).ok()?;
    let key = RsaPrivateKey::from_pkcs8_der(&der).ok()?;
    let target = sign_data(&expire, &crate::packet::encode_sjis(&data));
    let hashed = Sha1::digest(&target);
    let sig = key.sign(Pkcs1v15Sign::new::<Sha1>(), &hashed).ok()?;
    Some(UserquakeSignResult {
        signature: B64.encode(sig),
        expire,
        data,
    })
}

fn unique_suffix(now_naive: i64) -> String {
    // C#: DateTime.Now yyyyMMddHHmmssfff
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_millis())
        .unwrap_or(0);
    let s = timeutil::format_epsp_time(now_naive); // yyyy/MM/dd HH-mm-ss
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    format!("{}{:03}", digits, ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    // テスト専用 RSA-1024 鍵 (実ネットワークでは使わない)
    const TEST_PRIV: &str = "MIICeAIBADANBgkqhkiG9w0BAQEFAASCAmIwggJeAgEAAoGBAPDLYTw90r7zz2/JfXy6OZZpLMeHZ5CCj0vkeFEQqPLCSF4b7468WQFZtI25gqCCvKlNvV+S0ZN8n8WOfTVtjdTi2xQwGwjalthn9bS02YLCOLUfTNZOBoW/Aal6GG6vXMJrjjhV+P4QSiYvoKjPj1tT93yCChZLxwV7Ycyh8JjzAgMBAAECgYEAtWt2Qi4ON2J4eq/jhPLF6qYpX9eL1twXXMWxRNp5gBWS8py3m+IaaSMOHu2TFp4JyMFSmcyDbEysD+twOK3m+fUjhqHB8yQ0zqi+14n56QurOANFd+Y2gYnQ8BMznhc0+cxHaBIgIT9tf7GuQvq4I/4jMWEy2wZcjXH2pSNtGRECQQD53Q6vZDrsoTgszs38KtdPWyE+4cg1sJdx7DJ8mCNJr73w/E/jBwZoiiwG5jsLJ4P0gkh2fDBlF3InRF53tIspAkEA9rVNsRKxDO1nYQnVvNPhJdTVNzIN/4pybH1cDOKtDM5oAuyDI5/8j+w8y7t3q341i2V3Ib+TYxeu6xhhR+eiuwJBAPXkDOKgIbjjQ7Qc5OungXJP/Vyzt2LW4YM0bc7drcSDVcpFk5yZOj5A0+kKQ8rLXXmPiR5JQxsJQsbP6qOlIlkCQGtuul1g0V7axwj32m63KbVqwEqf7n6YUImz8XDfCRKpk5uqWNUbp0UZT8Q8Z7lzZWfFkKJOpaUiPBa+cCZ61V8CQQDcjnaCnzCerzlZ1GWXadWRSEgGdbQNlg6QY+mU9yYTCVXgUVJ/tfahQ0HHRE1L3n1GHteck3o2odC/sNSCNhd/";
    const TEST_PUB: &str = "MIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQDwy2E8PdK+889vyX18ujmWaSzHh2eQgo9L5HhREKjywkheG++OvFkBWbSNuYKggrypTb1fktGTfJ/Fjn01bY3U4tsUMBsI2pbYZ/W0tNmCwji1H0zWTgaFvwGpehhur1zCa444Vfj+EEomL6Coz49bU/d8ggoWS8cFe2HMofCY8wIDAQAB";

    #[test]
    fn sign_and_verify_roundtrip() {
        let now = crate::timeutil::parse_epsp_time("2026/12/24 13-15-40").unwrap();
        let r = sign_userquake(123, TEST_PRIV, "350", now).unwrap();
        // データ署名部だけを直接検証
        let ok = is_valid_signature(
            &sign_data(&r.expire, &crate::packet::encode_sjis(&r.data)),
            TEST_PUB,
            &r.signature,
        );
        assert!(ok);
        assert!(r.data.ends_with(",350"));
    }
    #[test]
    fn expired_and_invalid() {
        let now = crate::timeutil::parse_epsp_time("2026/12/24 13-15-40").unwrap();
        let r = verify_server_data(b"test", "2020/01/01 00-00-00", "AAAA", now);
        assert!(r.is_expired);
        assert!(!r.is_valid_signature);
    }
    #[test]
    fn proof_keys_parse() {
        for k in [SERVER_PROOF_KEY, PEER_PROOF_KEY] {
            let der = B64.decode(k).unwrap();
            assert!(RsaPublicKey::from_public_key_der(&der).is_ok());
        }
    }
}
