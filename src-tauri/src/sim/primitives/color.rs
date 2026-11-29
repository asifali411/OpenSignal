#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
  White, // unvisited
  Gray,  // on current recursion stack
  Black, // visited
}
