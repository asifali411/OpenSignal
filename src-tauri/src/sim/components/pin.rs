use crate::sim::types::{
  id::{NetId, PinId},
  pin_kind::PinKind,
};

#[derive(Debug, Clone)]
pub struct Pin {
  pub id: PinId,
  pub kind: PinKind,
  pub net: Option<NetId>,
}
