//! TikTok Stream Key Generator — GUI crate.
//!
//! Scope: get a TikTok LIVE RTMP stream URL + key (plus share URL) so OBS
//! can push the video. This is deliberately NOT an OBS clone: no scenes,
//! no sources, no encoder, no capture.
//!
//! Layout follows TikTok Live Studio: light, clean, tabbed
//! (LIVE / Chat / Stats / Audience / Safety).
//!
//! Real backend: [`backend::StreamlabsBackend`] (browser PKCE login,
/// memory-only token, category search, go-live/end). Chat/gift viewer pending.
pub mod app;
pub mod backend;
pub mod model;
pub mod panels;
pub mod theme;
