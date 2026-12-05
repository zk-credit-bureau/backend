use std::collections::HashSet;
use std::time::Instant;
use uuid::Uuid;

use super::messages::Channel;

pub struct WsConnection {
    pub id: Uuid,
    pub user_id: Uuid,
    pub stellar_address: String,
    pub subscriptions: HashSet<Channel>,
    pub connected_at: Instant,
    pub last_pong: Instant,
}

impl WsConnection {
    pub fn new(user_id: Uuid, stellar_address: String) -> Self {
        let now = Instant::now();
        Self {
            id: Uuid::new_v4(),
            user_id,
            stellar_address,
            subscriptions: HashSet::new(),
            connected_at: now,
            last_pong: now,
        }
    }

    pub fn subscribe(&mut self, channel: Channel) -> bool {
        self.subscriptions.insert(channel)
    }

    pub fn unsubscribe(&mut self, channel: &Channel) -> bool {
        self.subscriptions.remove(channel)
    }

    pub fn is_subscribed(&self, channel: &Channel) -> bool {
        self.subscriptions.contains(channel)
    }

    pub fn touch_pong(&mut self) {
        self.last_pong = Instant::now();
    }

    pub fn is_stale(&self, timeout_secs: u64) -> bool {
        self.last_pong.elapsed().as_secs() > timeout_secs
    }

    pub fn subscription_count(&self) -> usize {
        self.subscriptions.len()
    }

    pub fn uptime_secs(&self) -> u64 {
        self.connected_at.elapsed().as_secs()
    }
}

pub const MAX_SUBSCRIPTIONS_PER_CONNECTION: usize = 50;
pub const HEARTBEAT_INTERVAL_SECS: u64 = 30;
pub const STALE_CONNECTION_TIMEOUT_SECS: u64 = 90;
