//! Reconnect policy: pure, testable logic. The async client loop calls
//! [`decide`] on every failure and sleeps for the returned delay; it never
//! invents its own retry behaviour.
//!
//! Rules encoded here (see README.md §6):
//! - Every retry is a *full* cycle (re-check live → re-resolve room →
//!   re-sign → reconnect). Signed URLs expire in ~30 s and room ids change
//!   per stream, so there is no cheap "resume".
//! - Backoff doubles per consecutive failure, capped, with jitter so a
//!   flapping connection doesn't sync with TikTok's rate-limit windows.
//! - Blocked/captcha and user-not-found are terminal: stop, tell Ari.
//! - Sign-server rate limit gets a long fixed pause (free tier), not the
//!   normal backoff curve.
//! - Offline / stream-ended is not an error: go back to live polling.

use std::time::Duration;

use crate::transport::TransportError;

/// What the client loop should do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconnectDecision {
    /// Sleep `delay`, then run a full connect cycle.
    RetryAfter(Duration),
    /// Host offline / stream over: poll live-status at the poll interval.
    PollForLive,
    /// Terminal: surface to the user, do not retry automatically.
    Stop,
}

/// Exponential backoff with cap. Jitter is injected (`jitter_unit` in
/// `0.0..=1.0`, from whatever RNG the app already has) to keep this module
/// dependency-free and deterministic under test.
#[derive(Debug, Clone)]
pub struct ReconnectPolicy {
    pub base: Duration,
    pub cap: Duration,
    /// Pause after a sign-server rate limit (much longer than `cap`).
    pub sign_rate_limit_pause: Duration,
    /// A connection surviving at least this long resets the failure count.
    pub healthy_reset_after: Duration,
    consecutive_failures: u32,
}

impl Default for ReconnectPolicy {
    fn default() -> Self {
        Self {
            base: Duration::from_secs(1),
            cap: Duration::from_secs(60),
            sign_rate_limit_pause: Duration::from_secs(5 * 60),
            healthy_reset_after: Duration::from_secs(60),
            consecutive_failures: 0,
        }
    }
}

impl ReconnectPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    /// Delay for the next retry given the current failure streak.
    /// `jitter_unit` scales the delay by `0.5..=1.5`.
    pub fn next_delay(&self, jitter_unit: f64) -> Duration {
        let exp = self.consecutive_failures.min(16);
        let raw = self.base.saturating_mul(1u32 << exp).min(self.cap);
        let factor = 0.5 + jitter_unit.clamp(0.0, 1.0);
        raw.mul_f64(factor)
    }

    /// Record a failed connect cycle and decide what happens next.
    pub fn on_error(&mut self, err: &TransportError, jitter_unit: f64) -> ReconnectDecision {
        match err {
            TransportError::Offline | TransportError::StreamEnded => {
                self.consecutive_failures = 0;
                ReconnectDecision::PollForLive
            }
            TransportError::UserNotFound | TransportError::Blocked(_) => {
                ReconnectDecision::Stop
            }
            TransportError::SignRateLimited => {
                ReconnectDecision::RetryAfter(self.sign_rate_limit_pause)
            }
            TransportError::CredentialsExpired
            | TransportError::SignServerError(_)
            | TransportError::Network(_) => {
                let delay = self.next_delay(jitter_unit);
                self.consecutive_failures = self.consecutive_failures.saturating_add(1);
                ReconnectDecision::RetryAfter(delay)
            }
        }
    }

    /// Call when a connection drops after being up for `uptime`; a healthy
    /// run clears the streak so one drop after hours live retries fast.
    pub fn on_disconnect(&mut self, uptime: Duration) {
        if uptime >= self.healthy_reset_after {
            self.consecutive_failures = 0;
        }
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }
}

/// Stateless convenience wrapper around [`ReconnectPolicy::on_error`] for
/// callers that keep the policy elsewhere.
pub fn decide(
    policy: &mut ReconnectPolicy,
    err: &TransportError,
    jitter_unit: f64,
) -> ReconnectDecision {
    policy.on_error(err, jitter_unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_and_caps() {
        let mut p = ReconnectPolicy::new();
        let net = TransportError::Network("reset".into());
        // jitter 0.5 => factor 1.0, exact curve: 1,2,4,... capped at 60.
        assert_eq!(p.on_error(&net, 0.5), ReconnectDecision::RetryAfter(Duration::from_secs(1)));
        assert_eq!(p.on_error(&net, 0.5), ReconnectDecision::RetryAfter(Duration::from_secs(2)));
        for _ in 0..10 {
            p.on_error(&net, 0.5);
        }
        assert_eq!(p.next_delay(0.5), Duration::from_secs(60));
    }

    #[test]
    fn blocked_is_terminal_offline_polls() {
        let mut p = ReconnectPolicy::new();
        assert_eq!(
            p.on_error(&TransportError::Blocked("403".into()), 0.5),
            ReconnectDecision::Stop
        );
        assert_eq!(
            p.on_error(&TransportError::Offline, 0.5),
            ReconnectDecision::PollForLive
        );
        assert_eq!(p.consecutive_failures(), 0);
    }

    #[test]
    fn sign_rate_limit_gets_long_pause() {
        let mut p = ReconnectPolicy::new();
        assert_eq!(
            p.on_error(&TransportError::SignRateLimited, 0.5),
            ReconnectDecision::RetryAfter(Duration::from_secs(300))
        );
    }

    #[test]
    fn healthy_uptime_resets_streak() {
        let mut p = ReconnectPolicy::new();
        let net = TransportError::Network("x".into());
        p.on_error(&net, 0.5);
        p.on_error(&net, 0.5);
        p.on_disconnect(Duration::from_secs(3600));
        assert_eq!(p.consecutive_failures(), 0);
        assert_eq!(p.next_delay(0.5), Duration::from_secs(1));
    }
}
