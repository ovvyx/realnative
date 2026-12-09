# cards

Cards the user swipes away or turns over, drawn natively: SwiftUI on iOS, Jetpack Compose on
Android. A view module: no adapters to pass, the views are compiled with the app's generated UI.

| View | What |
|---|---|
| `swipe_card(content, left_stamp, right_stamp, left_label, right_label, on_left, on_right, on_release, hint)` | The top card of a deck: follows the finger (tilts, shrinks), shows a stamp per side, flies off past a fifth of its width or when flung, springs back otherwise. VoiceOver / TalkBack: the two labels are actions of the `pressable` inside the card. `hint`: sways right and left once, a second after it appears. |
| `flip_card(flipped, front, back)` | Two faces turned around the vertical axis (300 ms). Only the face shown takes touches and is read by screen readers. |

## Setup

1. `app-ui/Cargo.toml` (not app-logic: the module has no logic):
   ```toml
   realnative-cards = "0.1.0-alpha.10"   # or { path = "<framework>/modules/cards" }
   ```
2. Use the views in a screen:
   ```rust
   use cards::{flip_card, swipe_card};

   zstack![
       next_card(&vm.next).absolute_fill(),
       swipe_card(
           pressable(flip_card(vm.flipped, face(&vm.front), face(&vm.back)))
               .on_press(ui.send(DeckEvent::Flip))
               .pressed_opacity(1.0),
           stamp("AGAIN"),
           stamp("KNOWN"),
           "Again",
           "Known",
           ui.send(DeckEvent::Again),
           ui.send(DeckEvent::Known),
           ui.send(DeckEvent::Released),
           vm.hint,
       )
       .key(&vm.card_id),
   ]
   ```
3. `realnative generate`: the views are copied into the generated UI on both platforms.

Give `swipe_card` a `.key(..)` of the card, so each card is a new view. `on_release` runs as the
card starts flying (show the next card now), `on_left` / `on_right` when it is gone.

Both views take the whole size offered. On Android the moving and turning card is drawn once into a
texture (no text rasterized per frame), so swipes and flips stay smooth on low-end phones.

A demo with UI tests on both platforms: `examples/showcase`, screen `card_deck`
(`realnative run ios --screen card_deck`).
