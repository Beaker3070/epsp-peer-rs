//! HTTP取得の抽象化。既定は curl、native-http feature では ureq を使う。
use std::time::Duration;

pub trait HttpClient: Send + Sync {
    fn get_text(&self, url: &str, timeout: Duration) -> Result<String, String>;
}

#[cfg(not(feature = "native-http"))]
pub struct CurlHttpClient;
#[cfg(not(feature = "native-http"))]
impl HttpClient for CurlHttpClient {
    fn get_text(&self, url: &str, timeout: Duration) -> Result<String, String> {
        let out = std::process::Command::new("curl")
            .args(["-s", "--max-time", &timeout.as_secs().to_string(), url])
            .output()
            .map_err(|e| format!("curl実行失敗: {}", e))?;
        if !out.status.success() {
            return Err(format!("curl失敗: {}", out.status));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

#[cfg(feature = "native-http")]
pub struct UreqHttpClient;
#[cfg(feature = "native-http")]
impl HttpClient for UreqHttpClient {
    fn get_text(&self, url: &str, timeout: Duration) -> Result<String, String> {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .build()
            .new_agent();
        agent
            .get(url)
            .call()
            .map_err(|e| format!("HTTP取得失敗: {}", e))?
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("HTTP本文読み取り失敗: {}", e))
    }
}

pub fn default_http_client() -> Box<dyn HttpClient> {
    #[cfg(feature = "native-http")]
    {
        Box::new(UreqHttpClient)
    }
    #[cfg(not(feature = "native-http"))]
    {
        Box::new(CurlHttpClient)
    }
}
