# Dots and Boxes

The pen-and-paper game with a dice. Installable and playable offline on Android,
iOS and desktop. Written in Rust with [Leptos](https://leptos.dev) and compiled
to WebAssembly.

## Rules

1. Roll the dice at the start of your turn.
2. Draw exactly that many lines, each between two neighbouring dots.
3. Drawing the last side of a box claims it. It doesn't earn you extra lines.
4. When every line is drawn, the player with the most boxes wins.

Near the end there may be fewer lines left than the number rolled. Drawing the
remaining ones then finishes the round.

## Set up

Install [Rust](https://rustup.rs), then:

```sh
rustup target add wasm32-unknown-unknown
brew install trunk   # or: cargo install --locked trunk
```

## Run

```sh
trunk serve   # http://localhost:8090, reloads when you save
cargo test    # game rules, computer player and saved settings
```

Offline support is only on in release builds, so that caching doesn't hide your
changes. To try it, use a separate port: `trunk serve --release --port 8091`.

## Deploy

Every push to `main` is tested, built and deployed to
<https://dots-and-boxes-rho.vercel.app> by `.github/workflows/deploy.yml`.

To host it elsewhere, run `trunk build --release` and upload the `dist/` folder
to any static host. It must be served over HTTPS,
otherwise phones won't enable offline support or full installation.

## Code

| File | Purpose |
| --- | --- |
| `src/game.rs` | Rules and computer player |
| `src/settings.rs` | Saved settings and win counts |
| `src/browser.rs` | Vibration, installation and offline support |
| `src/main.rs` | User interface |
| `public/sw.js` | Service worker, which has to be JavaScript |

If you add a file the game needs offline, list it in `FILES` in `public/sw.js`.
`node scripts/make-icons.mjs` regenerates the icons.
# dots-and-box
