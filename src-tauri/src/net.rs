//! Ortak HTTP istemcisi.
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use std::sync::LazyLock;

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent("NeptuneMusic/27")
        .connect_timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .expect("HTTP istemcisi oluşturulamadı")
});

pub fn client() -> &'static reqwest::Client {
    &CLIENT
}

/// IPv6 adresi olan ama IPv6 üzerinden bağlanamayan ağlarda yt-dlp her bağlantıda önce IPv6'yı
/// dener ve dakikalarca bekler. Yalnızca IPv4 çalışıyorsa yt-dlp'ye IPv4 kullanması söylenir.
pub fn should_force_ipv4(v4_ok: Option<bool>, v6_ok: Option<bool>) -> bool {
    v4_ok == Some(true) && v6_ok == Some(false)
}

const FAMILY_TTL_MS: i64 = 30 * 60 * 1000;
const PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);
static FAMILY: LazyLock<tokio::sync::Mutex<Option<(i64, bool)>>> = LazyLock::new(Default::default);

async fn can_connect(addr: Option<std::net::SocketAddr>) -> Option<bool> {
    let addr = addr?;
    Some(matches!(tokio::time::timeout(PROBE_TIMEOUT, tokio::net::TcpStream::connect(addr)).await, Ok(Ok(_))))
}

/// YouTube'a IPv4 ve IPv6 ile aynı anda bağlanmayı dener; sonuç yarım saat saklanır.
/// `NEPTUNE_FORCE_IPV4=1` ya da `0` ile elle seçilebilir.
pub async fn youtube_needs_ipv4() -> bool {
    match std::env::var("NEPTUNE_FORCE_IPV4").as_deref() {
        Ok("1") => return true,
        Ok("0") => return false,
        _ => {}
    }
    let mut cached = FAMILY.lock().await;
    let now = crate::util::now_ms();
    if let Some((at, value)) = *cached {
        if now - at < FAMILY_TTL_MS {
            return value;
        }
    }
    let addrs: Vec<std::net::SocketAddr> = match tokio::time::timeout(PROBE_TIMEOUT, tokio::net::lookup_host(("www.youtube.com", 443))).await {
        Ok(Ok(found)) => found.collect(),
        _ => Vec::new(),
    };
    let v4 = addrs.iter().find(|a| a.is_ipv4()).copied();
    let v6 = addrs.iter().find(|a| a.is_ipv6()).copied();
    let value = if v6.is_some() {
        let (v4_ok, v6_ok) = tokio::join!(can_connect(v4), can_connect(v6));
        should_force_ipv4(v4_ok, v6_ok)
    } else {
        false
    };
    if value {
        log::info!("[ağ] IPv6 bağlantısı çalışmıyor; yt-dlp IPv4 ile çalıştırılacak");
    }
    // Ad çözülemediyse (bağlantı yok) sonuç saklanmaz; bağlantı gelince yeniden denenir.
    if !addrs.is_empty() {
        *cached = Some((now, value));
    }
    value
}

/// JavaScript encodeURIComponent ile aynı karakter kümesi.
const COMPONENT: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'!').remove(b'~').remove(b'*').remove(b'\'').remove(b'(').remove(b')');

pub fn encode_component(value: &str) -> String {
    utf8_percent_encode(value, COMPONENT).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_uri_component_ile_ayni() {
        assert_eq!(encode_component("a b&c=d/é!(x)"), "a%20b%26c%3Dd%2F%C3%A9!(x)");
    }

    #[test]
    fn ipv4_yalnizca_ipv6_bozuksa_zorlanir() {
        assert!(should_force_ipv4(Some(true), Some(false)));
        assert!(!should_force_ipv4(Some(true), Some(true)));
        assert!(!should_force_ipv4(Some(false), Some(false)), "hiç bağlantı yoksa değişiklik yapılmaz");
        assert!(!should_force_ipv4(None, Some(false)), "IPv4 adresi yoksa IPv6 bırakılmaz");
        assert!(!should_force_ipv4(Some(true), None));
    }
}
