//! Fetching a subscribed calendar file without letting the server be used to probe its own network: addresses that
//! resolve to loopback, private or link-local IPs are refused unless the administrator allows them.

use std::{
    error::Error as StdError,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration as StdDuration,
};

use reqwest::{Url, redirect};

use crate::i18n::{Language, tr_in};

/// Longest address accepted
const MAX_URL_LEN: usize = 2000;
/// Largest file fetched
pub(super) const MAX_BYTES: usize = 10 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const TIMEOUT: StdDuration = StdDuration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    InvalidUrl,
    /// The address points into a private network
    Blocked,
    Timeout,
    Unreachable,
    Status(u16),
    TooLarge,
    NotCalendar,
    TooManyEvents,
}

impl FetchError {
    pub fn message(&self, lang: Language) -> String {
        match self {
            Self::InvalidUrl => tr_in!(lang, "subscription.invalid_url"),
            Self::Blocked => tr_in!(lang, "subscription.blocked"),
            Self::Timeout => tr_in!(lang, "subscription.timeout"),
            Self::Unreachable => tr_in!(lang, "subscription.unreachable"),
            Self::Status(code) => tr_in!(lang, "subscription.http_status", status = code),
            Self::TooLarge => tr_in!(lang, "subscription.too_large", mb = MAX_BYTES / 1024 / 1024),
            Self::NotCalendar => tr_in!(lang, "subscription.not_calendar"),
            Self::TooManyEvents => tr_in!(lang, "subscription.too_many_events", max = super::feed::MAX_EVENTS),
        }
    }
}

/// Address as entered → address to fetch: `webcal(s)://` becomes `https://`, only `http`/`https` with a host.
pub fn normalize_url(input: &str) -> Result<Url, FetchError> {
    let s = input.trim();
    if s.is_empty() || s.len() > MAX_URL_LEN {
        return Err(FetchError::InvalidUrl);
    }
    let lower = s.to_ascii_lowercase();
    let s = if lower.starts_with("webcal://") {
        format!("https://{}", &s["webcal://".len()..])
    } else if lower.starts_with("webcals://") {
        format!("https://{}", &s["webcals://".len()..])
    } else {
        s.to_string()
    };
    let url = Url::parse(&s).map_err(|_| FetchError::InvalidUrl)?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none_or(str::is_empty) {
        return Err(FetchError::InvalidUrl);
    }
    Ok(url)
}

/// Whether an address is reachable on the public internet (no loopback, private, link-local … ranges).
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => {
            let seg = v6.segments();
            let seg0 = seg[0];
            // Addresses that carry an IPv4 address, which is where the connection may end up
            let v4 = |hi: u16, lo: u16| Ipv4Addr::from((u32::from(hi) << 16) | u32::from(lo));
            match seg {
                // Mapped ::ffff:0:0/96, NAT64 64:ff9b::/96
                [0, 0, 0, 0, 0, 0xffff, hi, lo] | [0x64, 0xff9b, 0, 0, 0, 0, hi, lo] => {
                    return is_public_v4(v4(hi, lo));
                }
                // 6to4 2002::/16
                [0x2002, hi, lo, ..] => return is_public_v4(v4(hi, lo)),
                // IPv4-compatible ::/96 (deprecated, includes ::1 and ::), local NAT64 64:ff9b:1::/48
                [0, 0, 0, 0, 0, 0, ..] | [0x64, 0xff9b, 1, ..] => return false,
                _ => {}
            }
            !(v6.is_multicast()
                || (seg0 & 0xfe00) == 0xfc00 // unique local fc00::/7
                || (seg0 & 0xffc0) == 0xfe80 // link-local fe80::/10
                || (seg0 & 0xffc0) == 0xfec0 // site-local (deprecated) fec0::/10
                || (seg0 == 0x2001 && v6.segments()[1] == 0x0db8)) // documentation
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    !(ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
        || o[0] == 0
        || (o[0] == 100 && (o[1] & 0xc0) == 64) // shared address space 100.64.0.0/10
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // IETF protocol assignments
        || (o[0] == 198 && (o[1] & 0xfe) == 18) // benchmarking 198.18.0.0/15
        || o[0] >= 240)
}

/// Marker error of the resolver, recognized again in reqwest's error chain
#[derive(Debug)]
struct BlockedAddress;

impl std::fmt::Display for BlockedAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("address not allowed")
    }
}

impl StdError for BlockedAddress {}

/// DNS resolver that drops non-public addresses (unless allowed), so redirects and DNS tricks cannot reach them either.
pub(crate) struct Resolver {
    pub(crate) allow_private: bool,
}

impl reqwest::dns::Resolve for Resolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let allow_private = self.allow_private;
        Box::pin(async move {
            let addrs: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|a| allow_private || is_public(a.ip()))
                .collect();
            if addrs.is_empty() {
                return Err(Box::new(BlockedAddress) as Box<dyn StdError + Send + Sync>);
            }
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// Host given as an IP address: the resolver is not asked, so it is checked here.
pub(super) fn literal_allowed(url: &Url, allow_private: bool) -> bool {
    let host = url.host_str().unwrap_or_default();
    match host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
        Ok(ip) => allow_private || is_public(ip),
        Err(_) => true,
    }
}

pub struct Fetcher {
    client: reqwest::Client,
    allow_private: bool,
    /// One refresh at a time, so a manual and a background refresh of the same calendar don't collide
    pub(super) apply_lock: tokio::sync::Mutex<()>,
}

/// Content of a fetched file
pub struct Feed {
    pub text: String,
}

impl Fetcher {
    pub fn new(allow_private: bool) -> anyhow::Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("Synchaven/", env!("SYNCHAVEN_VERSION"), " (calendar subscription)"))
            .timeout(TIMEOUT)
            .connect_timeout(StdDuration::from_secs(10))
            .dns_resolver(Arc::new(Resolver { allow_private }))
            .redirect(redirect::Policy::custom(move |attempt| {
                if attempt.previous().len() >= MAX_REDIRECTS {
                    attempt.error("too many redirects")
                } else if !matches!(attempt.url().scheme(), "http" | "https") {
                    attempt.error("unsupported scheme")
                } else if !literal_allowed(attempt.url(), allow_private) {
                    attempt.error(BlockedAddress)
                } else {
                    attempt.follow()
                }
            }))
            .build()?;
        Ok(Self { client, allow_private, apply_lock: tokio::sync::Mutex::new(()) })
    }

    pub async fn fetch(&self, url: &Url) -> Result<Feed, FetchError> {
        if !literal_allowed(url, self.allow_private) {
            return Err(FetchError::Blocked);
        }
        let mut res = self
            .client
            .get(url.clone())
            .header(reqwest::header::ACCEPT, "text/calendar, */*;q=0.5")
            .send()
            .await
            .map_err(|e| classify(&e))?;
        if !res.status().is_success() {
            return Err(FetchError::Status(res.status().as_u16()));
        }
        if res.content_length().is_some_and(|l| l > MAX_BYTES as u64) {
            return Err(FetchError::TooLarge);
        }
        let mut body = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(|e| classify(&e))? {
            if body.len() + chunk.len() > MAX_BYTES {
                return Err(FetchError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        let text = String::from_utf8_lossy(&body);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_string();
        Ok(Feed { text })
    }
}

fn classify(e: &reqwest::Error) -> FetchError {
    let mut source: Option<&(dyn StdError + 'static)> = Some(e);
    while let Some(s) = source {
        if s.is::<BlockedAddress>() {
            return FetchError::Blocked;
        }
        source = s.source();
    }
    if e.is_timeout() { FetchError::Timeout } else { FetchError::Unreachable }
}
