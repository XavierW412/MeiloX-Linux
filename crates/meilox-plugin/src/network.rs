use std::net::IpAddr;

use thiserror::Error;
use url::Url;

const MAX_NETWORK_GRANTS: usize = 32;

const BLOCKED_PUBLIC_WILDCARD_SUFFIXES: &[&str] = &[
    "com",
    "net",
    "org",
    "io",
    "dev",
    "app",
    "cn",
    "jp",
    "uk",
    "de",
    "fr",
    "co.uk",
    "com.cn",
    "net.cn",
    "org.cn",
    "co.jp",
    "github.io",
    "pages.dev",
    "vercel.app",
    "workers.dev",
];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum NetworkPolicyError {
    #[error("too many network grants ({0} > {MAX_NETWORK_GRANTS})")]
    TooManyGrants(usize),
    #[error("invalid network grant pattern '{0}'")]
    InvalidGrant(String),
    #[error("wildcard grant '{0}' targets a public suffix")]
    PublicSuffixWildcard(String),
    #[error("invalid URL '{0}'")]
    InvalidUrl(String),
    #[error("only HTTPS on port 443 is permitted")]
    SchemeOrPortDenied,
    #[error("userinfo and fragments are forbidden in plugin URLs")]
    ForbiddenUrlComponents,
    #[error("IP literals and local hostnames are forbidden")]
    ForbiddenHost,
    #[error("host '{0}' is not permitted by manifest network grants")]
    HostNotGranted(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum GrantRule {
    Exact(String),
    /// Matches descendants strictly below `.suffix` (never the apex itself).
    Subtree(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NetworkPolicy {
    rules: Vec<GrantRule>,
}

impl NetworkPolicy {
    pub fn from_grants(grants: &[String]) -> Result<Self, NetworkPolicyError> {
        if grants.len() > MAX_NETWORK_GRANTS {
            return Err(NetworkPolicyError::TooManyGrants(grants.len()));
        }
        let mut rules = Vec::with_capacity(grants.len());
        for raw in grants {
            let trimmed = raw.trim().to_ascii_lowercase();
            if let Some(suffix) = trimmed.strip_prefix("*.") {
                if !is_valid_hostname(suffix) || !suffix.contains('.') {
                    return Err(NetworkPolicyError::InvalidGrant(raw.clone()));
                }
                if BLOCKED_PUBLIC_WILDCARD_SUFFIXES.contains(&suffix) {
                    return Err(NetworkPolicyError::PublicSuffixWildcard(raw.clone()));
                }
                rules.push(GrantRule::Subtree(suffix.to_owned()));
            } else {
                if !is_valid_hostname(&trimmed) || !trimmed.contains('.') {
                    return Err(NetworkPolicyError::InvalidGrant(raw.clone()));
                }
                rules.push(GrantRule::Exact(trimmed));
            }
        }
        Ok(Self { rules })
    }

    /// Validates an outbound plugin URL against HTTPS:443 and declared domain grants.
    pub fn validate_url(&self, raw_url: &str) -> Result<Url, NetworkPolicyError> {
        let parsed =
            Url::parse(raw_url).map_err(|_| NetworkPolicyError::InvalidUrl(raw_url.to_owned()))?;
        if parsed.scheme() != "https" || parsed.port_or_known_default() != Some(443) {
            return Err(NetworkPolicyError::SchemeOrPortDenied);
        }
        if !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.fragment().is_some()
        {
            return Err(NetworkPolicyError::ForbiddenUrlComponents);
        }
        let host = parsed
            .host_str()
            .ok_or(NetworkPolicyError::ForbiddenHost)?
            .to_ascii_lowercase();
        if host.parse::<IpAddr>().is_ok() || is_local_hostname(&host) {
            return Err(NetworkPolicyError::ForbiddenHost);
        }

        if self.allows_host(&host) {
            Ok(parsed)
        } else {
            Err(NetworkPolicyError::HostNotGranted(host))
        }
    }

    pub fn allows_host(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        self.rules.iter().any(|rule| match rule {
            GrantRule::Exact(exact) => host == *exact,
            GrantRule::Subtree(suffix) => {
                host.len() > suffix.len() + 1
                    && host.ends_with(suffix)
                    && host.as_bytes()[host.len() - suffix.len() - 1] == b'.'
            }
        })
    }
}

fn is_local_hostname(host: &str) -> bool {
    host == "localhost"
        || host.ends_with(".localhost")
        || matches!(host.rsplit('.').next(), Some("local"))
}

fn is_valid_hostname(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 || host.contains('*') || host.parse::<IpAddr>().is_ok() {
        return false;
    }
    if is_local_hostname(host) {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtree_grant_matches_descendants_but_not_apex_or_lookalike() {
        let policy = NetworkPolicy::from_grants(&[
            "api.example.com".to_owned(),
            "*.music.126.net".to_owned(),
        ])
        .expect("valid grants");

        assert!(
            policy
                .validate_url("https://api.example.com/v1/search")
                .is_ok()
        );
        assert!(
            policy
                .validate_url("https://m803.music.126.net/a.flac")
                .is_ok()
        );
        assert!(
            policy
                .validate_url("https://deep.m803.music.126.net/a.flac")
                .is_ok()
        );

        // Apex excluded by MeiloX spec
        assert_eq!(
            policy.validate_url("https://music.126.net/a.flac"),
            Err(NetworkPolicyError::HostNotGranted(
                "music.126.net".to_owned()
            ))
        );
        // Lookalike suffix rejected
        assert_eq!(
            policy.validate_url("https://evilmusic.126.net/a.flac"),
            Err(NetworkPolicyError::HostNotGranted(
                "evilmusic.126.net".to_owned()
            ))
        );
        // HTTP / custom port / IP literal / userinfo rejected
        assert_eq!(
            policy.validate_url("http://api.example.com/v1"),
            Err(NetworkPolicyError::SchemeOrPortDenied)
        );
        assert_eq!(
            policy.validate_url("https://api.example.com:8443/v1"),
            Err(NetworkPolicyError::SchemeOrPortDenied)
        );
        assert_eq!(
            policy.validate_url("https://127.0.0.1/v1"),
            Err(NetworkPolicyError::ForbiddenHost)
        );
        assert_eq!(
            policy.validate_url("https://user@api.example.com/v1"),
            Err(NetworkPolicyError::ForbiddenUrlComponents)
        );
    }

    #[test]
    fn rejects_public_suffix_wildcards() {
        assert_eq!(
            NetworkPolicy::from_grants(&["*.github.io".to_owned()]),
            Err(NetworkPolicyError::PublicSuffixWildcard(
                "*.github.io".to_owned()
            ))
        );
        assert_eq!(
            NetworkPolicy::from_grants(&["*.co.uk".to_owned()]),
            Err(NetworkPolicyError::PublicSuffixWildcard(
                "*.co.uk".to_owned()
            ))
        );
    }
}
