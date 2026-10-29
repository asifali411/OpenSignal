use indexmap::IndexSet;
use serde::{Deserialize, Serialize};

use crate::protocol::{Event, Scope};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionSnapshot {
  pub visible: Vec<Scope>,
  pub open: Option<Scope>,
}

#[derive(Debug, Clone)]
pub struct SubscriptionManager {
  visible: IndexSet<Scope>,
  open: Option<Scope>,
}

impl SubscriptionManager {
  pub fn new() -> Self {
    let mut visible = IndexSet::new();
    visible.insert(Scope::Root);
    Self {
      visible,
      open: Some(Scope::Root),
    }
  }

  pub fn set_visible(&mut self, scopes: impl IntoIterator<Item = Scope>) {
    self.visible.clear();
    self.visible.insert(Scope::Root);
    self.visible.extend(scopes);
  }

  pub fn open(&mut self, scope: Scope) {
    self.open = Some(scope);
  }

  pub fn close(&mut self) {
    self.open = None;
  }

  pub fn visible(&self) -> impl Iterator<Item = Scope> + '_ {
    self.visible.iter().copied()
  }

  pub fn open_scope(&self) -> Option<Scope> {
    self.open
  }

  pub fn is_subscribed(&self, scope: Scope) -> bool {
    self.visible.contains(&scope) || self.open == Some(scope)
  }

  pub fn should_emit(&self, event: &Event) -> bool {
    match event {
      Event::Ack
      | Event::Rejected { .. }
      | Event::WireRejected { .. }
      | Event::Tick { .. }
      | Event::SimState { .. }
      | Event::ScopeOpened { .. }
      | Event::ScopeClosed { .. } => true,
      _ => event
        .scope()
        .map_or(true, |scope| self.is_subscribed(scope)),
    }
  }

  pub fn filter(&self, events: impl IntoIterator<Item = Event>) -> Vec<Event> {
    events
      .into_iter()
      .filter(|event| self.should_emit(event))
      .collect()
  }

  pub fn snapshot(&self) -> SubscriptionSnapshot {
    SubscriptionSnapshot {
      visible: self.visible.iter().copied().collect(),
      open: self.open,
    }
  }
}

impl Default for SubscriptionManager {
  fn default() -> Self {
    Self::new()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{
    protocol::Event,
    sim::primitives::{
      id::{ChipDefId, PinId},
      value::LogicValue,
    },
  };
  use uuid::Uuid;

  fn chip_scope() -> Scope {
    Scope::Chip {
      def_id: ChipDefId(Uuid::new_v4()),
    }
  }

  fn pin_event(scope: Scope) -> Event {
    Event::SetPin {
      scope,
      pin_id: PinId(Uuid::new_v4()),
      value: LogicValue::Bit(true),
    }
  }

  #[test]
  fn root_is_subscribed_by_default() {
    let manager = SubscriptionManager::new();
    assert!(manager.is_subscribed(Scope::Root));
    assert_eq!(manager.open_scope(), Some(Scope::Root));
  }

  #[test]
  fn visible_scopes_replace_previous_set_but_keep_root() {
    let mut manager = SubscriptionManager::new();
    let a = chip_scope();
    let b = chip_scope();
    manager.set_visible([a]);
    manager.set_visible([b]);

    assert!(manager.is_subscribed(Scope::Root));
    assert!(!manager.is_subscribed(a));
    assert!(manager.is_subscribed(b));
  }

  #[test]
  fn open_scope_is_subscribed() {
    let mut manager = SubscriptionManager::new();
    let scope = chip_scope();
    manager.open(scope);
    assert!(manager.is_subscribed(scope));

    manager.close();
    assert!(!manager.is_subscribed(scope));
  }

  #[test]
  fn filter_drops_events_from_unsubscribed_scopes() {
    let mut manager = SubscriptionManager::new();
    let subscribed = chip_scope();
    let other = chip_scope();
    manager.set_visible([subscribed]);

    let kept = pin_event(subscribed);
    let events = manager.filter(vec![
      kept.clone(),
      pin_event(other),
      Event::Tick { tick: 3 },
    ]);

    assert_eq!(events, vec![kept, Event::Tick { tick: 3 }]);
  }

  #[test]
  fn snapshot_reports_visible_and_open_scopes() {
    let mut manager = SubscriptionManager::new();
    let visible = chip_scope();
    let open = chip_scope();
    manager.set_visible([visible]);
    manager.open(open);

    let snapshot = manager.snapshot();
    assert_eq!(snapshot.visible, vec![Scope::Root, visible]);
    assert_eq!(snapshot.open, Some(open));
  }
}
