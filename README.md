# 🦀🍪 Cookie Learning (QL)

## Demo
![demo](./assets/demo.gif)

## What's up?

This is literally just a Q-learning demo built with Bevy where a cute lil crab goes on a treasure hunt for cookies. The crab is tryna find the best path to get that cookie reward using reinforcement learning.

## Why should you care?

- 🦀 **Rust-powered** game dev with Bevy engine
- 🧠 **Q-learning algorithm** in action - watch the AI learn from trial and error
- 🍪 **Cookie hunting** - literally the most important quest ever
- 🎮 **Simple controls** - press SPACE to start learning, P to pause, R to reset

## The tea on how it works

1. Crab starts at a random position
2. Cookie is waiting somewhere else on the grid
3. Crab uses Q-learning to figure out the best moves (up/down/left/right)
4. Gets +10 points for finding the cookie, -1 for each step
5. Eventually becomes a cookie-finding pro

## Quick Start
```bash
cargo run
```

## Controls
- **SPACE**: Start learning
- **P**: Pause learning
- **R**: Reset crab and cookie positions

## The deets

- Built with: **Bevy 0.17** (game engine)
- Grid size: 3x3 tiles
- Learning rate: 0.2
- Discount factor: 0.9
- Vibes: ✨ Educational ✨
