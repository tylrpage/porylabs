# How every card word is read

Every word of the card DSL, as card files write it (the `card!` keys and every `pub fn` of
`solver/src/cards/dsl.rs`), as the forward search's relevance reads it
([ADR 0009](../../../docs/adr/0009-solver-pillars.md), "One list of how every word is read";
[the forward search](../../../docs/forward-search.md)). Written by the test in `tests/words.rs` from the
descriptions in `describe.rs`: don't edit it by hand. The test fails when this file is stale or a
public word has no row.

Each row is a value of the word's fields, and what its description says:

- the cards it **moves**, what it **changes**, what it **needs** or reads, and, for a play, where it is
  used from, what sets it off and its limits;
- **nothing**, and why;
- **not known**: what is missing. The part of a card that uses it isn't supported: it is left out and the
  answer names it. Where the rest of the part counts, only what it may bring besides is named.

What a card may do now, what it costs and which cards it takes at least are the engine's.

**202 words: 123 read, 64 needing nothing, 15 not known for some value** (6 of those only for what they may bring besides what is read).

## Not known

- `whenever_put_onto_bench` a script that moves or changes something: **not known**, though the rest of the part counts: what it does each time a Pokémon is put onto a Bench
- `discard` from `Deck`, from `DeckTop`, from `DeckBottom`, from `Active`, from `Bench`, from `Discard`, from `Prizes`, from `LostZone`, from `Stadium`, from `Pending`, from `Stack`, from `Attached`: **not known**: cards moved from or to a place the engine doesn't move them for this word
- `search` `Hand` to anywhere else, `Deck` to anywhere else, `DeckTop` to anywhere, `DeckBottom` to anywhere, `Active` to anywhere, `Bench` to anywhere, `Discard` to anywhere else, `Prizes` to anywhere, `LostZone` to anywhere, `Stadium` to anywhere, `Pending` to anywhere, `Stack` to anywhere, `Attached` to anywhere: **not known**: cards moved from or to a place the engine doesn't move them for this word
- `attach` from `Hand`, from `DeckTop`, from `DeckBottom`, from `Active`, from `Bench`, from `Prizes`, from `LostZone`, from `Stadium`, from `Pending`, from `Stack`, from `Attached`: **not known**: cards moved from or to a place the engine doesn't move them for this word
- `attach` from `AnotherPokemon`, more than 1: **not known**: several cards moved from the player's Pokémon to others
- `of_different_types` with `first_into_your_hand(2)`, not known: **not known**: several cards of different types found for the hand
- `devolve`: moves a card that is `Pokemon` and `Evolution` (yours), chosen: under or on a Pokémon, in its stack → the hand; moves any card (yours), chosen, at most 1: under or on a Pokémon, in its stack → in play; changes the Active's Special Conditions; needs a card that is `Pokemon` in play; **not known**: a Knock Out it may bring, and the Prize cards taken for it
- `look_at_top` to `Bench`, not known: **not known**: cards moved from or to a place the engine doesn't move them for this word
- `during_this_turn` `can_evolve_the_turn_played`, `can_evolve_on_your_first_turn_or_the_turn_played`: **not known**: a Pokémon that may evolve early for the rest of a turn
- `during_this_turn` `hp` (more), `hp` (more) for the opponent's Active, `hp` (less), `hp` (less) for the opponent's Active: **not known**, though the rest of the part counts: a Knock Out it may bring, and the Prize cards taken for it
- `during_this_turn` `keeps_when_evolving` (Poisoned), `keeps_when_evolving` (Poisoned) for the opponent's Active, `keeps_when_evolving` (Burned), `keeps_when_evolving` (Burned) for the opponent's Active, `keeps_when_evolving` (Asleep), `keeps_when_evolving` (Asleep) for the opponent's Active, `keeps_when_evolving` (Paralyzed), `keeps_when_evolving` (Paralyzed) for the opponent's Active: **not known**: evolving that doesn't let the Active retreat
- `unclassified`: **not known**: a kind of effect nobody has read
- `you_played_this_turn`: **not known**: which Supporter the player has played this turn
- `damage_counters`: **not known**, though the rest of the part counts: a Knock Out it may bring, and the Prize cards taken for it
- `damage_counters_for_each`: **not known**, though the rest of the part counts: a Knock Out it may bring, and the Prize cards taken for it
- `move_damage_counters`: **not known**, though the rest of the part counts: a Knock Out it may bring, and the Prize cards taken for it
- `hp` more, less: **not known**, though the rest of the part counts: a Knock Out it may bring, and the Prize cards taken for it
- `keeps_when_evolving` Poisoned, Burned, Asleep, Paralyzed: **not known**: evolving that doesn't let the Active retreat

## Every word

<details>
<summary><b>The card (<code>card!</code>)</b> (20 words: 11 read, 8 needing nothing, 1 not known for some value)</summary>

The keys of a card file: what kind of play each part of the card is.

<details>
<summary><code>ability</code>: read</summary>

- used from: in play

</details>

<details>
<summary><code>any_players</code>: nothing</summary>

- nothing: whose Bench: it is read as one that may run

</details>

<details>
<summary><code>attack</code>: nothing</summary>

- nothing: an attack's own text, run after this turn's goal is checked; a word in it that isn't known is still named, as the attack's

</details>

<details>
<summary><code>continuous</code>: read</summary>

- makes a Retreat Cost less; in force while its card is: in play

</details>

<details>
<summary><code>during_their_turn</code>: nothing</summary>

- nothing: in whose turn: it is read as one that may run

</details>

<details>
<summary><code>energy</code>: read</summary>

- `energy:` in `card!`: nothing: what it provides on a Pokémon is the engine's answer, and any Energy card counts as one that may pay a cost
- `energy()`, a filter: a card that is `Energy`

</details>

<details>
<summary><code>if_holder</code>: nothing</summary>

- nothing: it runs when the opponent's attack damages its Pokémon, after this turn; a word in it that isn't known is still named

</details>

<details>
<summary><code>item</code>: read</summary>

- `item:` in `card!`: used from: the hand; takes its card from the hand; limit: not while Items are locked out
- `item()`, a filter: a card that is `Item`

</details>

<details>
<summary><code>name</code>: nothing</summary>

- nothing: which card it is: a card's text is described the same whatever its name

</details>

<details>
<summary><code>once_during_each_players_turn</code>: read</summary>

- used from: the Stadium's place; limit: the Stadium in play once a turn

</details>

<details>
<summary><code>onto</code>: read</summary>

- runs when its card moves: the hand → attached to a Pokémon; needs a card that is `Pokemon` and `Stage(Basic)` in play

</details>

<details>
<summary><code>print</code>: nothing</summary>

- nothing: which card it is: a card's text is described the same whatever its name

</details>

<details>
<summary><code>put_onto_bench</code>: read</summary>

- runs when a card that is `Pokemon` and `Stage(Basic)` is put onto a Bench

</details>

<details>
<summary><code>review</code>: nothing</summary>

- nothing: which card it is: a card's text is described the same whatever its name

</details>

<details>
<summary><code>stadium</code>: read</summary>

- makes a Retreat Cost less; in force while its card is: the Stadium's place

</details>

<details>
<summary><code>supporter</code>: read</summary>

- `supporter:` in `card!`: used from: the hand; takes its card from the hand; limit: one Supporter a turn; limit: not on the first turn of the player going first
- `supporter()`, a filter: a card that is `Supporter`

</details>

<details>
<summary><code>tool</code>: read</summary>

- makes a Retreat Cost less; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>when_attached_from_hand</code>: read</summary>

- runs when its card moves: the hand → attached to a Pokémon

</details>

<details>
<summary><code>when_damaged_by_an_attack</code>: nothing</summary>

- nothing: it runs when the opponent's attack damages its Pokémon, after this turn; a word in it that isn't known is still named

</details>

<details>
<summary><code>whenever_put_onto_bench</code>: not known for some values</summary>

- a script that moves or changes something: **not known**, though the rest of the part counts: what it does each time a Pokémon is put onto a Bench
- a script that does neither: runs when a card that is `Pokemon` and `Stage(Basic)` is put onto a Bench

</details>

</details>

<details>
<summary><b>Scripts and Abilities</b> (21 words: 14 read, 7 needing nothing, 0 not known for some value)</summary>

The shape of a script or an Ability: its conditions, costs, steps, limits and triggers.

<details>
<summary><code>choose_one</code>: read</summary>

- option 1 (one of a choice): [moves any card (yours), whichever come off the deck, at most 1: the deck → the hand]; option 2 (one of a choice): [moves any card (yours), whichever come off the deck, at most 2: the deck → the hand]

</details>

<details>
<summary><code>does_nothing_unless</code>: nothing</summary>

- nothing: an attack's own text, run after this turn's goal is checked; a word in it that isn't known is still named, as the attack's

</details>

<details>
<summary><code>flip_a_coin</code>: nothing</summary>

- nothing: a chance; what heads does is read on its own

</details>

<details>
<summary><code>if_heads</code>: nothing</summary>

- nothing: a chance; what heads does is read on its own

</details>

<details>
<summary><code>if_you_do</code>: read</summary>

- after a `discard` from the hand: option 1 (may be left): [moves any card (yours), chosen, at most 1: the hand → the discard pile; moves any card (yours), whichever come off the deck, at most 1: the deck → the hand]
- after cards attached to this Pokémon leave play: option 1 (may be left): [moves a card that is `Energy` (yours), chosen, at most 1: attached to a Pokémon → the discard pile; moves any card (yours), whichever come off the deck, at most 1: the deck → the hand; needs on its Pokémon a card that is `Energy`]

</details>

<details>
<summary><code>knocks_out_itself</code>: nothing</summary>

- nothing: a mark another card's restriction reads: the engine's

</details>

<details>
<summary><code>may</code>: nothing</summary>

- nothing: the player's choice, which the engine asks

</details>

<details>
<summary><code>not_affected_by_effects_on_opponents_active</code>: nothing</summary>

- nothing: an attack's own text, run after this turn's goal is checked; a word in it that isn't known is still named, as the attack's

</details>

<details>
<summary><code>not_affected_by_weakness_or_resistance</code>: nothing</summary>

- nothing: an attack's own text, run after this turn's goal is checked; a word in it that isn't known is still named, as the attack's

</details>

<details>
<summary><code>once_per_turn</code>: read</summary>

- used from: in play; limit: once a turn for each Pokémon

</details>

<details>
<summary><code>only_if</code>: read</summary>

- `only_if(discard(Hand, 2))`: moves any card (yours), chosen, at most 2: the hand → the discard pile

</details>

<details>
<summary><code>only_one_per_turn_named</code>: read</summary>

- used from: in play; limit: one Ability a turn with X in its name

</details>

<details>
<summary><code>provided</code>: read</summary>

- `provided(in_play_named("X"))`: needs a card that is `Pokemon` and `Named("X")` in play

</details>

<details>
<summary><code>put_this_pokemon_onto_your_bench</code>: read</summary>

- moves any card (yours), the card whose text it is, at most 1: the hand → the Bench

</details>

<details>
<summary><code>then</code>: read</summary>

- `draw(1).then(shuffle_deck())`: moves any card (yours), whichever come off the deck, at most 1: the deck → the hand; moves any card (yours), every one: a known place in the deck → the deck

</details>

<details>
<summary><code>usable_on_your_first_turn_going_first</code>: read</summary>

- used from: the hand; takes its card from the hand; limit: one Supporter a turn

</details>

<details>
<summary><code>used_from_your_hand</code>: read</summary>

- used from: the hand

</details>

<details>
<summary><code>when</code>: read</summary>

- `when(in_play_named("X"), …)`: needs a card that is `Pokemon` and `Named("X")` in play
- `.when(stadium_in_play("X"))` on a continuous effect: makes a Retreat Cost less; in force while its card is: attached to a Pokémon; needs the Stadium X in play
- `.when(filter)` on what an Energy provides: nothing: what it provides on a Pokémon is the engine's answer, and any Energy card counts as one that may pay a cost

</details>

<details>
<summary><code>when_played_from_hand_to_bench</code>: read</summary>

- runs when its card moves: the hand → the Bench

</details>

<details>
<summary><code>when_played_from_hand_to_evolve</code>: read</summary>

- runs when its card moves: the hand → on top of the Pokémon it evolves from

</details>

<details>
<summary><code>you_may</code>: read</summary>

- `you_may(draw(1))`: option 1 (may be left): [moves any card (yours), whichever come off the deck, at most 1: the deck → the hand]
- `you_may(search(…).then(shuffle_deck()))`: option 1 (may be left): [moves any card (yours), chosen, at most 2: the deck → the hand; moves any card (yours), every one: a known place in the deck → the deck]

</details>

</details>

<details>
<summary><b>Moves of cards</b> (35 words: 26 read, 1 needing nothing, 8 not known for some value)</summary>

The effects that move cards.

<details>
<summary><code>all_on_1</code>: read</summary>

- `benched_pokemon(Yours)`: moves a card that is `Energy` (yours), chosen, at most 2: the discard pile → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench
- `active_pokemon(Yours)`: moves a card that is `Energy` (yours), chosen, at most 2: the discard pile → attached to the Active; needs a card that is `Pokemon` in play
- `pokemon_in_play(Yours)`: moves a card that is `Energy` (yours), chosen, at most 2: the discard pile → attached to a Pokémon; needs a card that is `Pokemon` in play

</details>

<details>
<summary><code>any_pokemon_in_play</code>: read</summary>

- moves a card that is `Tool` (either player's), chosen, at most 2: attached to a Pokémon → the discard pile

</details>

<details>
<summary><code>attach</code>: not known for some values</summary>

- `exactly(1)`: moves a card that is `Energy` (yours), chosen, at most 1: the discard pile → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench
- `up_to(2)`: moves a card that is `Energy` (yours), chosen, at most 2: the discard pile → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench
- `any_number()`: moves a card that is `Energy` (yours), chosen: the discard pile → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench
- `all()`, `one_on_each`: moves a card that is `Energy` (yours), chosen: the discard pile → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench, as many as there are
- from `Hand`, from `DeckTop`, from `DeckBottom`, from `Active`, from `Bench`, from `Prizes`, from `LostZone`, from `Stadium`, from `Pending`, from `Stack`, from `Attached`: **not known**: cards moved from or to a place the engine doesn't move them for this word
- from `Deck`, `up_to(1)`: moves a card that is `Energy` (yours), chosen, at most 1: the deck → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench
- from `Deck`, `up_to(2)`: moves a card that is `Energy` (yours), chosen, at most 2: the deck → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench
- from `Deck`, `up_to(2)`, `one_on_each`: moves a card that is `Energy` (yours), chosen, at most 2: the deck → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench, up to 2 of them
- from `Deck`, `up_to(5)`, `in_any_way`: moves a card that is `Energy` (yours), chosen, at most 5: the deck → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench
- from `AnotherPokemon`, `exactly(1)`: moves a card that is `Energy` (yours), chosen, at most 1: attached to a Pokémon → attached to a Pokémon; needs a card that is `Pokemon` in play; needs a card that is `Pokemon` in play, up to 2 of them
- from `AnotherPokemon`, `exactly(1)`, to `benched_pokemon(Yours)`: moves a card that is `Energy` (yours), chosen, at most 1: attached to a Pokémon → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench; needs a card that is `Pokemon` in play, up to 2 of them
- from `AnotherPokemon`, more than 1: **not known**: several cards moved from the player's Pokémon to others

</details>

<details>
<summary><code>attached</code>: read</summary>

- `Yours`: moves a card that is `Energy` (yours), chosen, at most 1: attached to a Pokémon → the discard pile
- `Opponents`: moves a card that is `Energy` (the opponent's), chosen, at most 1: attached to a Pokémon → the discard pile

</details>

<details>
<summary><code>devolve</code>: read, but for a Knock Out it may bring</summary>

- moves a card that is `Pokemon` and `Evolution` (yours), chosen: under or on a Pokémon, in its stack → the hand; moves any card (yours), chosen, at most 1: under or on a Pokémon, in its stack → in play; changes the Active's Special Conditions; needs a card that is `Pokemon` in play; **not known**: a Knock Out it may bring, and the Prize cards taken for it

</details>

<details>
<summary><code>discard</code>: not known for some values</summary>

- from `Hand`: moves any card (yours), chosen, at most 1: the hand → the discard pile
- from `Deck`, from `DeckTop`, from `DeckBottom`, from `Active`, from `Bench`, from `Discard`, from `Prizes`, from `LostZone`, from `Stadium`, from `Pending`, from `Stack`, from `Attached`: **not known**: cards moved from or to a place the engine doesn't move them for this word

</details>

<details>
<summary><code>discard_your_hand</code>: read</summary>

- moves any card (yours), every one: the hand → the discard pile

</details>

<details>
<summary><code>draw</code>: read</summary>

- moves any card (yours), whichever come off the deck, at most 2: the deck → the hand

</details>

<details>
<summary><code>draw_until</code>: read</summary>

- moves any card (yours), whichever come off the deck: the deck → the hand; reads the hand's size

</details>

<details>
<summary><code>during_this_turn</code>: not known for some values</summary>

- `attack_cost` (more), `attack_cost` (more) for the opponent's Active, `attack_cost` (less), `attack_cost` (less) for the opponent's Active, `attack_cost` (set), `attack_cost` (set) for the opponent's Active (read alike: which one isn't read): changes an attack's cost
- `retreat_cost` (more), `retreat_cost` (more) for the opponent's Active (read alike: which one isn't read): makes a Retreat Cost more
- `retreat_cost` (less), `retreat_cost` (less) for the opponent's Active, `retreat_cost` (set), `retreat_cost` (set) for the opponent's Active (read alike: which one isn't read): makes a Retreat Cost less
- `damage_done`, `damage_done` for the opponent's Active, `damage_taken`, `damage_taken` for the opponent's Active, `prevent_damage_from_attacks`, `prevent_damage_from_attacks` for the opponent's Active, `prevent_all_damage_from_attacks`, `prevent_all_damage_from_attacks` for the opponent's Active, `prevent_effects_of_attacks`, `prevent_effects_of_attacks` for the opponent's Active, `weakness` (none), `weakness` (none) for the opponent's Active, `weakness` (a type), `weakness` (a type) for the opponent's Active, `resistance` (none), `resistance` (none) for the opponent's Active, `resistance` (a type), `resistance` (a type) for the opponent's Active: nothing: an attack's damage, and the turn ends with the attack
- `attack_twice`, `attack_twice` for the opponent's Active: nothing: the goal is checked before the first attack
- `can_evolve_the_turn_played`, `can_evolve_on_your_first_turn_or_the_turn_played`: **not known**: a Pokémon that may evolve early for the rest of a turn
- `can_evolve_the_turn_played` for the opponent's Active, `can_evolve_on_your_first_turn_or_the_turn_played` for the opponent's Active: nothing: the opponent's Pokémon don't evolve during your turn
- `hp` (more), `hp` (more) for the opponent's Active, `hp` (less), `hp` (less) for the opponent's Active: **not known**, though the rest of the part counts: a Knock Out it may bring, and the Prize cards taken for it
- `prize_cards`, `prize_cards` for the opponent's Active: nothing: how many Prize cards a Knock Out gives: named by what Knocks Out
- `no_abilities`, `no_abilities` for the opponent's Active, `no_abilities_except`, `no_abilities_except` for the opponent's Active, `no_knock_out_itself_abilities`, `no_knock_out_itself_abilities` for the opponent's Active (read alike: which one isn't read): takes Abilities away
- `cant_play_ace_spec`, `cant_play_ace_spec` for the opponent's Active (read alike: which one isn't read): stops ACE SPEC cards
- `no_special_conditions`, `no_special_conditions` for the opponent's Active (read alike: which one isn't read): changes the Active's Special Conditions
- `keeps_when_evolving` (Confused), `keeps_when_evolving` (Confused) for the opponent's Active: nothing: a Confused Pokémon can retreat and attack
- `keeps_when_evolving` (Poisoned), `keeps_when_evolving` (Poisoned) for the opponent's Active, `keeps_when_evolving` (Burned), `keeps_when_evolving` (Burned) for the opponent's Active, `keeps_when_evolving` (Asleep), `keeps_when_evolving` (Asleep) for the opponent's Active, `keeps_when_evolving` (Paralyzed), `keeps_when_evolving` (Paralyzed) for the opponent's Active: **not known**: evolving that doesn't let the Active retreat

</details>

<details>
<summary><code>each_player</code>: read</summary>

- on a draw: moves any card (yours), whichever come off the deck, at most 4: the deck → the hand; moves any card (the opponent's), whichever come off the deck, at most 4: the deck → the hand
- on a shuffle of the hand: moves any card (either player's), every one: the hand → the deck; moves any card (either player's), every one: a known place in the deck → the deck

</details>

<details>
<summary><code>evolve_from_deck</code>: read</summary>

- moves any card (yours), chosen, at most 1: the deck → on top of the Pokémon it evolves from, whatever the timing rule says

</details>

<details>
<summary><code>evolve_skipping_stage_1</code>: read</summary>

- moves a card that is `Pokemon` and `Stage(Stage2)` (yours), chosen, at most 1: the hand → on top of a Basic Pokémon two stages below

</details>

<details>
<summary><code>first_into_your_hand</code>: read</summary>

- 1 of 2: moves a card that is `Energy` (yours), chosen, at most 1: the deck → the hand; moves a card that is `Energy` (yours), chosen, at most 1: the deck → attached to a Pokémon; needs a card that is `Pokemon` in play
- 2 of 3: moves a card that is `Energy` (yours), chosen, at most 2: the deck → the hand; moves a card that is `Energy` (yours), chosen, at most 1: the deck → attached to a Pokémon; needs a card that is `Pokemon` in play

</details>

<details>
<summary><code>for_each</code>: read</summary>

- `opponents_benched_pokemon()`: moves any card (yours), whichever come off the deck: the deck → the hand; reads how many are on the Bench (the opponent's)
- `card_discarded()`: nothing: how many cards were discarded: that is the move of the step that discards them; the draw is read as one of any size

</details>

<details>
<summary><code>hand_to_bottom_of_deck</code>: read</summary>

- `Yours`: moves any card (yours), every one: the hand → the bottom of the deck
- `Opponents`: moves any card (the opponent's), every one: the hand → the bottom of the deck

</details>

<details>
<summary><code>in_any_way</code>: read</summary>

- `benched_pokemon(Yours)`: moves a card that is `Energy` (yours), chosen, at most 2: the discard pile → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench
- `active_pokemon(Yours)`: moves a card that is `Energy` (yours), chosen, at most 2: the discard pile → attached to the Active; needs a card that is `Pokemon` in play
- `pokemon_in_play(Yours)`: moves a card that is `Energy` (yours), chosen, at most 2: the discard pile → attached to a Pokémon; needs a card that is `Pokemon` in play

</details>

<details>
<summary><code>instead</code>: read</summary>

- moves any card (yours), whichever come off the deck, at most 8: the deck → the hand; needs a number of Prize cards left, which only a Knock Out changes this turn

</details>

<details>
<summary><code>leaves_play</code>: read</summary>

- `whole(this_pokemon())` to `Hand`: moves any card (yours), of the Pokémon whose text it is: in play → the hand; moves any card (yours), of the Pokémon whose text it is: under or on a Pokémon, in its stack → the hand; moves any card (yours), of the Pokémon whose text it is: attached to a Pokémon → the hand
- `whole(this_pokemon())` to `Discard`: moves any card (yours), of the Pokémon whose text it is: in play → the discard pile; moves any card (yours), of the Pokémon whose text it is: under or on a Pokémon, in its stack → the discard pile; moves any card (yours), of the Pokémon whose text it is: attached to a Pokémon → the discard pile
- `whole(this_pokemon())` to `Deck`: moves any card (yours), of the Pokémon whose text it is: in play → the deck; moves any card (yours), of the Pokémon whose text it is: under or on a Pokémon, in its stack → the deck; moves any card (yours), of the Pokémon whose text it is: attached to a Pokémon → the deck; moves any card (yours), every one: a known place in the deck → the deck
- `attached(energy(), all(), this_pokemon())` to `Hand`: moves a card that is `Energy` (yours), of the Pokémon whose text it is: attached to a Pokémon → the hand
- `attached(energy(), all(), this_pokemon())` to `Discard`: moves a card that is `Energy` (yours), of the Pokémon whose text it is: attached to a Pokémon → the discard pile
- `attached(energy(), all(), this_pokemon())` to `Deck`: moves a card that is `Energy` (yours), of the Pokémon whose text it is: attached to a Pokémon → the deck; moves any card (yours), every one: a known place in the deck → the deck
- `attached(pokemon_tool(), 1, every(pokemon_in_play(Opponents)))` to `Hand`: moves a card that is `Tool` (the opponent's), chosen, at most 1: attached to a Pokémon → the hand
- `attached(pokemon_tool(), 1, every(pokemon_in_play(Opponents)))` to `Discard`: moves a card that is `Tool` (the opponent's), chosen, at most 1: attached to a Pokémon → the discard pile
- `attached(pokemon_tool(), 1, every(pokemon_in_play(Opponents)))` to `Deck`: moves a card that is `Tool` (the opponent's), chosen, at most 1: attached to a Pokémon → the deck; moves any card (the opponent's), every one: a known place in the deck → the deck
- `attached(special_energy(), 1, choose(1, pokemon_in_play(Opponents)))` to `Hand`: moves a card that is `SpecialEnergy` (the opponent's), chosen, at most 1: attached to a Pokémon → the hand
- `attached(special_energy(), 1, choose(1, pokemon_in_play(Opponents)))` to `Discard`: moves a card that is `SpecialEnergy` (the opponent's), chosen, at most 1: attached to a Pokémon → the discard pile
- `attached(special_energy(), 1, choose(1, pokemon_in_play(Opponents)))` to `Deck`: moves a card that is `SpecialEnergy` (the opponent's), chosen, at most 1: attached to a Pokémon → the deck; moves any card (the opponent's), every one: a known place in the deck → the deck
- `attached(pokemon_tool().or(special_energy()), all(), every(pokemon_in_play(Opponents)))` to `Hand`: moves a card that is `Tool`, or a card that is `SpecialEnergy` (the opponent's), every one: attached to a Pokémon → the hand
- `attached(pokemon_tool().or(special_energy()), all(), every(pokemon_in_play(Opponents)))` to `Discard`: moves a card that is `Tool`, or a card that is `SpecialEnergy` (the opponent's), every one: attached to a Pokémon → the discard pile
- `attached(pokemon_tool().or(special_energy()), all(), every(pokemon_in_play(Opponents)))` to `Deck`: moves a card that is `Tool`, or a card that is `SpecialEnergy` (the opponent's), every one: attached to a Pokémon → the deck; moves any card (the opponent's), every one: a known place in the deck → the deck
- `the_stadium()` to `Hand`: moves a card that is `Stadium` (either player's), every one, at most 1: the Stadium's place → the hand
- `the_stadium()` to `Discard`: moves a card that is `Stadium` (either player's), every one, at most 1: the Stadium's place → the discard pile
- `the_stadium()` to `Deck`: moves a card that is `Stadium` (either player's), every one, at most 1: the Stadium's place → the deck; moves any card (either player's), every one: a known place in the deck → the deck

</details>

<details>
<summary><code>look_at_top</code>: not known for some values</summary>

- `ShuffledIn`: moves a card that is `Supporter` (yours), chosen among those that come off the deck, at most 1: the deck → the hand; moves any card (yours), every one: a known place in the deck → the deck
- `OnTheBottom`: moves any card (yours), chosen among those that come off the deck, at most 1: the deck → the hand; moves any card (yours), whichever come off the deck, at most 2: the deck → the bottom of the deck
- `Discarded`: moves any card (yours), chosen among those that come off the deck, at most 2: the deck → the hand; moves any card (yours), whichever come off the deck, at most 6: the deck → the discard pile
- `any_number()`: moves a card that is `Supporter` (yours), chosen among those that come off the deck, at most 4: the deck → the hand; moves any card (yours), every one: a known place in the deck → the deck
- to `Bench`, not known: **not known**: cards moved from or to a place the engine doesn't move them for this word
- to `this_pokemon()`: moves a card that is `BasicEnergy` (yours), chosen among those that come off the deck, at most 1: the deck → attached to a Pokémon; moves any card (yours), whichever come off the deck, at most 4: the deck → the bottom of the deck
- `any_number()`, `in_any_way(pokemon_in_play(Yours))`: moves a card that is `Energy` (yours), chosen among those that come off the deck, at most 4: the deck → attached to a Pokémon; moves any card (yours), every one: a known place in the deck → the deck; needs a card that is `Pokemon` in play
- `up_to(1)`, `all_on_1(benched_pokemon(Yours))`: moves a card that is `Energy` (yours), chosen among those that come off the deck, at most 1: the deck → attached to a Benched Pokémon; moves any card (yours), every one: a known place in the deck → the deck; needs a card that is `Pokemon` on the Bench
- `up_to(2)`, `one_on_each(benched_pokemon(Yours))`: moves a card that is `Energy` (yours), chosen among those that come off the deck, at most 2: the deck → attached to a Benched Pokémon; moves any card (yours), every one: a known place in the deck → the deck; needs a card that is `Pokemon` on the Bench, up to 2 of them

</details>

<details>
<summary><code>of</code>: read</summary>

- on a discard: moves a card that is `Energy` (yours), chosen, at most 1: the hand → the discard pile
- on a switch: moves a card that is `Pokemon` and `Stage(Basic)` (yours), chosen, at most 1: the Bench → the Active Spot; moves any card (yours), every one, at most 1: the Active Spot → the Bench

</details>

<details>
<summary><code>of_active</code>: read</summary>

- moves any card (yours), chosen, at most 1: the Bench → the Active Spot; moves a card that is `Pokemon` and `Stage(Basic)` (yours), every one, at most 1: the Active Spot → the Bench

</details>

<details>
<summary><code>of_different_types</code>: not known for some values</summary>

- all onto a Pokémon: moves a card that is `Energy` (yours), chosen, at most 2: the deck → attached to a Pokémon; needs a card that is `Pokemon` in play
- with `first_into_your_hand(1)`: moves a card that is `Energy` (yours), chosen, at most 1: the deck → the hand; moves a card that is `Energy` (yours), chosen, at most 1: the deck → attached to a Pokémon; needs a card that is `Pokemon` in play
- with `first_into_your_hand(2)`, not known: **not known**: several cards of different types found for the hand

</details>

<details>
<summary><code>one_on_each</code>: read</summary>

- `benched_pokemon(Yours)`: moves a card that is `Energy` (yours), chosen, at most 2: the discard pile → attached to a Benched Pokémon; needs a card that is `Pokemon` on the Bench, up to 2 of them
- `active_pokemon(Yours)`: moves a card that is `Energy` (yours), chosen, at most 2: the discard pile → attached to the Active; needs a card that is `Pokemon` in play, up to 2 of them
- `pokemon_in_play(Yours)`: moves a card that is `Energy` (yours), chosen, at most 2: the discard pile → attached to a Pokémon; needs a card that is `Pokemon` in play, up to 2 of them

</details>

<details>
<summary><code>opponent_draws</code>: read</summary>

- moves any card (the opponent's), whichever come off the deck, at most 3: the deck → the hand

</details>

<details>
<summary><code>reveal</code>: nothing</summary>

- on a search, on an attach from the deck: nothing: what the opponent sees: nothing the goal or a play reads

</details>

<details>
<summary><code>search</code>: not known for some values</summary>

- `Hand` to `DeckTop`: moves any card (yours), chosen, at most 1: the hand → the top of the deck
- `Hand` to anywhere else, `Deck` to anywhere else, `DeckTop` to anywhere, `DeckBottom` to anywhere, `Active` to anywhere, `Bench` to anywhere, `Discard` to anywhere else, `Prizes` to anywhere, `LostZone` to anywhere, `Stadium` to anywhere, `Pending` to anywhere, `Stack` to anywhere, `Attached` to anywhere: **not known**: cards moved from or to a place the engine doesn't move them for this word
- `Deck` to `Hand`: moves any card (yours), chosen, at most 1: the deck → the hand
- `Deck` to `DeckTop`: moves any card (yours), chosen, at most 1: the deck → the top of the deck; moves any card (yours), every one: a known place in the deck → the deck
- `Deck` to `Bench`: moves any card (yours), chosen, at most 1: the deck → the Bench
- `Deck` to `Discard`: moves any card (yours), chosen, at most 1: the deck → the discard pile
- `Discard` to `Hand`: moves any card (yours), chosen, at most 1: the discard pile → the hand
- `Discard` to `Deck`: moves any card (yours), chosen, at most 1: the discard pile → the deck

</details>

<details>
<summary><code>shuffle_deck</code>: read</summary>

- moves any card (yours), every one: a known place in the deck → the deck

</details>

<details>
<summary><code>shuffle_hand_into_deck</code>: read</summary>

- moves any card (yours), every one: the hand → the deck; moves any card (yours), every one: a known place in the deck → the deck

</details>

<details>
<summary><code>switch_active</code>: read</summary>

- moves any card (yours), chosen, at most 1: the Bench → the Active Spot; moves any card (yours), every one, at most 1: the Active Spot → the Bench

</details>

<details>
<summary><code>switch_in_opponents_benched</code>: read</summary>

- moves any card (the opponent's), chosen, at most 1: the Bench → the Active Spot; moves any card (the opponent's), every one, at most 1: the Active Spot → the Bench

</details>

<details>
<summary><code>the_stadium</code>: read</summary>

- moves a card that is `Stadium` (either player's), every one, at most 1: the Stadium's place → the discard pile

</details>

<details>
<summary><code>this_pokemon</code>: read</summary>

- as a step: moves a card that is `Energy` (yours), chosen, at most 1: attached to a Pokémon → the discard pile
- as a cost: needs on its Pokémon a card that is `Energy`; moves a card that is `Energy` (yours), chosen, at most 1: attached to a Pokémon → the discard pile

</details>

<details>
<summary><code>unclassified</code>: not known</summary>

- **not known**: a kind of effect nobody has read

</details>

<details>
<summary><code>whole</code>: read</summary>

- `Yours`: moves any card (yours), chosen, at most 1: in play → the hand; moves any card (yours), chosen: under or on a Pokémon, in its stack → the hand; moves any card (yours), chosen: attached to a Pokémon → the hand
- `Opponents`: moves any card (the opponent's), chosen, at most 1: in play → the hand; moves any card (the opponent's), chosen: under or on a Pokémon, in its stack → the hand; moves any card (the opponent's), chosen: attached to a Pokémon → the hand

</details>

</details>

<details>
<summary><b>Amounts</b> (11 words: 5 read, 6 needing nothing, 0 not known for some value)</summary>

How many cards a step takes, or what an amount counts.

<details>
<summary><code>all</code>: read</summary>

- moves a card that is `Energy` (yours), of the Pokémon whose text it is: attached to a Pokémon → the discard pile

</details>

<details>
<summary><code>any_number</code>: read</summary>

- moves any card (yours), chosen: the hand → the discard pile

</details>

<details>
<summary><code>card_discarded</code>: nothing</summary>

- nothing: how many cards were discarded: that is the move of the step that discards them; the draw is read as one of any size

</details>

<details>
<summary><code>cards_in_your_hand</code>: nothing</summary>

- in `damage_for_each`, in `damage_counters_for_each`, in `damage_to_for_each`: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>coin_heads</code>: nothing</summary>

- in `damage_for_each`: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>energy_attached</code>: nothing</summary>

- in `damage_for_each`, in `damage_counters_for_each`, in `damage_to_for_each`: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>exactly</code>: read</summary>

- `exactly(2)`: moves any card (yours), chosen, at most 2: the hand → the discard pile

</details>

<details>
<summary><code>heads_until_tails</code>: nothing</summary>

- in `damage_for_each`: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>opponents_benched_pokemon</code>: read</summary>

- moves any card (yours), whichever come off the deck: the deck → the hand; reads how many are on the Bench (the opponent's)

</details>

<details>
<summary><code>prize_cards_your_opponent_took</code>: nothing</summary>

- in `damage_for_each`, in `damage_counters_for_each`, in `damage_to_for_each`: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>up_to</code>: read</summary>

- `up_to(2)`: moves any card (yours), chosen, at most 2: the hand → the discard pile

</details>

</details>

<details>
<summary><b>Conditions</b> (18 words: 17 read, 0 needing nothing, 1 not known for some value)</summary>

What a `provided`, a `when`, an `instead` or a continuous effect's `.when` checks.

<details>
<summary><code>attached_to_your_active</code>: read</summary>

- needs an earlier step of the play to have moved a card: anywhere → attached to the Active

</details>

<details>
<summary><code>drew_any</code>: read</summary>

- needs an earlier step of the play to have moved a card: the deck → the hand

</details>

<details>
<summary><code>in_play</code>: read</summary>

- needs a card that is `Pokemon` and `Tera` in play

</details>

<details>
<summary><code>in_play_named</code>: read</summary>

- needs a card that is `Pokemon` and `Named("X")` in play

</details>

<details>
<summary><code>knocked_out_during_opponents_last_turn</code>: read</summary>

- needs what an earlier turn decided, asked of the engine: `KnockedOutLastTurn(Filter { all: [], or: None })`

</details>

<details>
<summary><code>knocked_out_during_opponents_last_turn_of</code>: read</summary>

- needs what an earlier turn decided, asked of the engine: `KnockedOutLastTurn(Filter { all: [Pokemon], or: None })`

</details>

<details>
<summary><code>more_prizes_than_opponent</code>: read</summary>

- needs a number of Prize cards left, which only a Knock Out changes this turn

</details>

<details>
<summary><code>on_bench</code>: read</summary>

- needs a card that is `Pokemon` and `Named("X")` on the Bench

</details>

<details>
<summary><code>opponent_has_prizes</code>: read</summary>

- needs a number of Prize cards left, which only a Knock Out changes this turn

</details>

<details>
<summary><code>opponent_has_prizes_at_most</code>: read</summary>

- needs a number of Prize cards left, which only a Knock Out changes this turn

</details>

<details>
<summary><code>opponents_active_is</code>: read</summary>

- needs the opponent's Active to be any card

</details>

<details>
<summary><code>prizes_remaining</code>: read</summary>

- needs a number of Prize cards left, which only a Knock Out changes this turn

</details>

<details>
<summary><code>put_any_in_deck</code>: read</summary>

- needs an earlier step of the play to have moved a card: the hand → a known place in the deck

</details>

<details>
<summary><code>stadium_in_play</code>: read</summary>

- needs the Stadium X in play

</details>

<details>
<summary><code>this_pokemon_has_energy</code>: read</summary>

- `Grass`, `Fire`, `Water`, `Lightning`, `Psychic`, `Fighting`, `Darkness`, `Metal`, `Dragon`, `Colorless` (read alike: which one isn't read): needs on its Pokémon a card that is `Energy`

</details>

<details>
<summary><code>this_pokemon_is_active</code>: read</summary>

- needs its Pokémon Active

</details>

<details>
<summary><code>you_played_this_turn</code>: not known</summary>

- **not known**: which Supporter the player has played this turn

</details>

<details>
<summary><code>you_switched</code>: read</summary>

- needs an earlier step of the play to have moved a card: the Bench → the Active Spot

</details>

</details>

<details>
<summary><b>Filters</b> (25 words: 25 read, 0 needing nothing, 0 not known for some value)</summary>

Which cards a step takes or a need asks for: passed on as written, and whether a card passes is the engine's.

<details>
<summary><code>ancient</code>: read</summary>

- a card that is `Ancient`

</details>

<details>
<summary><code>any_card</code>: read</summary>

- any card

</details>

<details>
<summary><code>basic_energy</code>: read</summary>

- a card that is `BasicEnergy`

</details>

<details>
<summary><code>basic_pokemon</code>: read</summary>

- a card that is `Pokemon` and `Stage(Basic)`

</details>

<details>
<summary><code>evolution_pokemon</code>: read</summary>

- a card that is `Pokemon` and `Evolution`

</details>

<details>
<summary><code>ex</code>: read</summary>

- a card that is `Ex`

</details>

<details>
<summary><code>except_named</code>: read</summary>

- a card that is `NotNamed("X")`

</details>

<details>
<summary><code>future</code>: read</summary>

- a card that is `Future`

</details>

<details>
<summary><code>hp_at_most</code>: read</summary>

- a card that is `HpAtMost(70)`

</details>

<details>
<summary><code>mega_evolution_ex</code>: read</summary>

- a card that is `MegaEvolutionEx`

</details>

<details>
<summary><code>named</code>: read</summary>

- a card that is `Named("X")`

</details>

<details>
<summary><code>not_of_type</code>: read</summary>

- `Grass`: a card that is `NotOfType(Grass)`
- `Fire`: a card that is `NotOfType(Fire)`
- `Water`: a card that is `NotOfType(Water)`
- `Lightning`: a card that is `NotOfType(Lightning)`
- `Psychic`: a card that is `NotOfType(Psychic)`
- `Fighting`: a card that is `NotOfType(Fighting)`
- `Darkness`: a card that is `NotOfType(Darkness)`
- `Metal`: a card that is `NotOfType(Metal)`
- `Dragon`: a card that is `NotOfType(Dragon)`
- `Colorless`: a card that is `NotOfType(Colorless)`

</details>

<details>
<summary><code>of_stage</code>: read</summary>

- `Basic`: a card that is `Stage(Basic)`
- `Stage1`: a card that is `Stage(Stage1)`
- `Stage2`: a card that is `Stage(Stage2)`

</details>

<details>
<summary><code>of_trainer</code>: read</summary>

- a card that is `Pokemon` and `InName("X")`

</details>

<details>
<summary><code>of_type</code>: read</summary>

- `Grass`: a card that is `OfType(Grass)`
- `Fire`: a card that is `OfType(Fire)`
- `Water`: a card that is `OfType(Water)`
- `Lightning`: a card that is `OfType(Lightning)`
- `Psychic`: a card that is `OfType(Psychic)`
- `Fighting`: a card that is `OfType(Fighting)`
- `Darkness`: a card that is `OfType(Darkness)`
- `Metal`: a card that is `OfType(Metal)`
- `Dragon`: a card that is `OfType(Dragon)`
- `Colorless`: a card that is `OfType(Colorless)`

</details>

<details>
<summary><code>or</code>: read</summary>

- a card that is `Pokemon`, or a card that is `Energy`

</details>

<details>
<summary><code>pokemon</code>: read</summary>

- a card that is `Pokemon`

</details>

<details>
<summary><code>pokemon_tool</code>: read</summary>

- a card that is `Tool`

</details>

<details>
<summary><code>special_energy</code>: read</summary>

- a card that is `SpecialEnergy`

</details>

<details>
<summary><code>stadium_card</code>: read</summary>

- a card that is `Stadium`

</details>

<details>
<summary><code>tera</code>: read</summary>

- a card that is `Tera`

</details>

<details>
<summary><code>trainer_card</code>: read</summary>

- a card that is `Trainer`

</details>

<details>
<summary><code>with_in_name</code>: read</summary>

- a card that is `InName("X")`

</details>

<details>
<summary><code>without_abilities</code>: read</summary>

- a card that is `NoAbilities`

</details>

<details>
<summary><code>without_rule_box</code>: read</summary>

- a card that is `NoRuleBox`

</details>

</details>

<details>
<summary><b>Damage, Special Conditions and the next turn</b> (28 words: 1 read, 24 needing nothing, 3 not known for some value)</summary>

What an attack or an effect does to Pokémon rather than to where cards are.

<details>
<summary><code>active_pokemon</code>: nothing</summary>

- `Yours`, `Opponents`: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>benched_pokemon</code>: nothing</summary>

- `Yours`, `Opponents`: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>choose</code>: nothing</summary>

- `Yours`, `Opponents`: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>damage_counters</code>: not known</summary>

- **not known**, though the rest of the part counts: a Knock Out it may bring, and the Prize cards taken for it

</details>

<details>
<summary><code>damage_counters_for_each</code>: not known</summary>

- **not known**, though the rest of the part counts: a Knock Out it may bring, and the Prize cards taken for it

</details>

<details>
<summary><code>damage_for_each</code>: nothing</summary>

- nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>damage_to</code>: nothing</summary>

- nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>damage_to_for_each</code>: nothing</summary>

- nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>defending_cant_attack_next_turn</code>: nothing</summary>

- nothing: an attack's, in force during a later turn

</details>

<details>
<summary><code>defending_cant_retreat_next_turn</code>: nothing</summary>

- nothing: an attack's, in force during a later turn

</details>

<details>
<summary><code>during_opponents_next_turn</code>: nothing</summary>

- nothing: an attack's, in force during a later turn

</details>

<details>
<summary><code>during_your_next_turn</code>: nothing</summary>

- nothing: an attack's, in force during a later turn

</details>

<details>
<summary><code>every</code>: nothing</summary>

- `Yours`, `Opponents`: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>from_1_pokemon</code>: nothing</summary>

- nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>move_damage_counters</code>: not known</summary>

- **not known**, though the rest of the part counts: a Knock Out it may bring, and the Prize cards taken for it

</details>

<details>
<summary><code>on_attacking_pokemon</code>: nothing</summary>

- nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>on_opponents_active</code>: nothing</summary>

- nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>on_opponents_benched_in_any_way</code>: nothing</summary>

- nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>on_that_pokemon</code>: nothing</summary>

- nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>on_the_defending_pokemon</code>: nothing</summary>

- nothing: an attack's, in force during a later turn

</details>

<details>
<summary><code>opponent_cant_play_items_next_turn</code>: nothing</summary>

- nothing: an attack's, in force during a later turn

</details>

<details>
<summary><code>opponents_active_is_now</code>: nothing</summary>

- `Asleep`, `Confused`, `Paralyzed`, `Poisoned`, `Burned`: nothing: no goal or play of the player's reads the opponent's Special Conditions

</details>

<details>
<summary><code>pokemon_in_play</code>: nothing</summary>

- `Yours`, `Opponents`: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>self_damage</code>: nothing</summary>

- nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>this_pokemon_cant_attack_next_turn</code>: nothing</summary>

- nothing: an attack's, in force during a later turn

</details>

<details>
<summary><code>this_pokemon_cant_use_next_turn</code>: nothing</summary>

- nothing: an attack's, in force during a later turn

</details>

<details>
<summary><code>with_damage_counters</code>: nothing</summary>

- nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>your_active_is_now</code>: read</summary>

- `Asleep`, `Confused`, `Paralyzed` (read alike: which one isn't read): changes the Active's Special Conditions
- `Poisoned`, `Burned`: nothing: damage between turns

</details>

</details>

<details>
<summary><b>Continuous effects</b> (44 words: 24 read, 18 needing nothing, 2 not known for some value)</summary>

Modifiers and restrictions of a card in play, or of a play "during this turn".

<details>
<summary><code>and</code>: nothing</summary>

- nothing: what it provides on a Pokémon is the engine's answer, and any Energy card counts as one that may pay a cost

</details>

<details>
<summary><code>attack_cost</code>: read</summary>

- more, less, set (read alike: which one isn't read): changes an attack's cost; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>attack_damage</code>: nothing</summary>

- nothing: how many Prize cards a Knock Out gives: named by what Knocks Out

</details>

<details>
<summary><code>attack_twice</code>: nothing</summary>

- nothing: the goal is checked before the first attack

</details>

<details>
<summary><code>can_evolve_on_your_first_turn_or_the_turn_played</code>: read</summary>

- lets a Pokémon evolve when the timing rule says it can't; evolves: its own Pokémon → any card: a player's first turn, and the turn it came into play, evolved or was devolved; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>can_evolve_the_turn_played</code>: read</summary>

- lets a Pokémon evolve when the timing rule says it can't; evolves: a card that is `Pokemon` and `OfType(Grass)` → a card that is `Pokemon` and `OfType(Grass)`: the turn it came into play or evolved, not on a player's first turn; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>cant_play_ace_spec</code>: read</summary>

- stops ACE SPEC cards; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>damage_done</code>: nothing</summary>

- nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>damage_taken</code>: nothing</summary>

- nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>each_pokemon_in_play</code>: nothing</summary>

- nothing: whose Pokémon or play it is for: a change counts whenever what it changes is wanted, and the engine says for whom it holds

</details>

<details>
<summary><code>has_a_tool_attached</code>: read</summary>

- makes a Retreat Cost less; in force while its card is: attached to a Pokémon; needs on its Pokémon a card that is `Tool`

</details>

<details>
<summary><code>has_energy_attached</code>: read</summary>

- makes a Retreat Cost less; in force while its card is: attached to a Pokémon; needs on its Pokémon a card that is `Energy`

</details>

<details>
<summary><code>holder</code>: read</summary>

- makes a Retreat Cost less; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>hp</code>: not known</summary>

- more, less: **not known**, though the rest of the part counts: a Knock Out it may bring, and the Prize cards taken for it

</details>

<details>
<summary><code>if_knocked_out_by</code>: nothing</summary>

- nothing: how many Prize cards a Knock Out gives: named by what Knocks Out

</details>

<details>
<summary><code>in_the_active_spot</code>: read</summary>

- makes a Retreat Cost less; in force while its card is: attached to a Pokémon; needs its Pokémon Active

</details>

<details>
<summary><code>keeps_when_evolving</code>: not known for some values</summary>

- Confused: nothing: a Confused Pokémon can retreat and attack
- Poisoned, Burned, Asleep, Paralyzed: **not known**: evolving that doesn't let the Active retreat

</details>

<details>
<summary><code>less</code>: read</summary>

- in `retreat_cost`: makes a Retreat Cost less; in force while its card is: attached to a Pokémon
- in `attack_cost`: changes an attack's cost; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>more</code>: read</summary>

- in `retreat_cost`: makes a Retreat Cost more; in force while its card is: attached to a Pokémon
- in `attack_cost`: changes an attack's cost; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>no_abilities</code>: read</summary>

- takes Abilities away; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>no_abilities_except</code>: read</summary>

- takes Abilities away; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>no_knock_out_itself_abilities</code>: read</summary>

- takes Abilities away; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>no_special_conditions</code>: read</summary>

- changes the Active's Special Conditions; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>of_attack</code>: read</summary>

- changes an attack's cost; in force while its card is: the Active Spot

</details>

<details>
<summary><code>opponents_active</code>: read</summary>

- makes a Retreat Cost less; for the opponent's Active; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>prevent_all_damage_from_attacks</code>: nothing</summary>

- nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>prevent_damage_from_attacks</code>: nothing</summary>

- nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>prevent_effects_of_attacks</code>: nothing</summary>

- nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>prize_cards</code>: nothing</summary>

- nothing: how many Prize cards a Knock Out gives: named by what Knocks Out

</details>

<details>
<summary><code>provides</code>: nothing</summary>

- `Grass`, `Fire`, `Water`, `Lightning`, `Psychic`, `Fighting`, `Darkness`, `Metal`, `Dragon`, `Colorless`: nothing: what it provides on a Pokémon is the engine's answer, and any Energy card counts as one that may pay a cost

</details>

<details>
<summary><code>provides_every_type</code>: nothing</summary>

- `1`, `2`: nothing: what it provides on a Pokémon is the engine's answer, and any Energy card counts as one that may pay a cost

</details>

<details>
<summary><code>resistance</code>: nothing</summary>

- none, a type: nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>retreat_cost</code>: read</summary>

- more: makes a Retreat Cost more; in force while its card is: attached to a Pokémon
- less, set (read alike: which one isn't read): makes a Retreat Cost less; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>set</code>: read</summary>

- in `retreat_cost`: makes a Retreat Cost less; in force while its card is: attached to a Pokémon
- in `attack_cost`: changes an attack's cost; in force while its card is: attached to a Pokémon

</details>

<details>
<summary><code>that</code>: read</summary>

- on the player's Pokémon: makes a Retreat Cost less; in force while its card is: attached to a Pokémon; needs a card that is `Pokemon` and `Stage(Basic)` in play
- on the opponent's Active: makes a Retreat Cost less; for the opponent's Active; in force while its card is: attached to a Pokémon
- on `damage_to`'s Pokémon: nothing: how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is named by the word this is written in

</details>

<details>
<summary><code>that_is</code>: read</summary>

- makes a Retreat Cost less; in force while its card is: attached to a Pokémon; needs on its Pokémon a card that is `Energy`

</details>

<details>
<summary><code>to</code>: read</summary>

- the opponent's Active: makes a Retreat Cost less; for the opponent's Active; in force while its card is: attached to a Pokémon
- any other: nothing: whose Pokémon or play it is for: a change counts whenever what it changes is wanted, and the engine says for whom it holds

</details>

<details>
<summary><code>used_by</code>: nothing</summary>

- nothing: how many Prize cards a Knock Out gives: named by what Knocks Out

</details>

<details>
<summary><code>weakness</code>: nothing</summary>

- none, a type: nothing: an attack's damage, and the turn ends with the attack

</details>

<details>
<summary><code>when_holder</code>: read</summary>

- makes a Retreat Cost less; in force while its card is: attached to a Pokémon; needs a card that is `Pokemon` and `Stage(Basic)` in play

</details>

<details>
<summary><code>while_holder</code>: read</summary>

- makes a Retreat Cost less; in force while its card is: attached to a Pokémon; needs its Pokémon Active

</details>

<details>
<summary><code>your_benched_pokemon</code>: read</summary>

- any: makes a Retreat Cost less; in force while its card is: attached to a Pokémon; needs any card on the Bench
- `.that(filter)`: makes a Retreat Cost less; in force while its card is: attached to a Pokémon; needs a card that is `Pokemon` and `Stage(Basic)` on the Bench

</details>

<details>
<summary><code>your_opponent</code>: nothing</summary>

- nothing: whose Pokémon or play it is for: a change counts whenever what it changes is wanted, and the engine says for whom it holds

</details>

<details>
<summary><code>your_pokemon</code>: nothing</summary>

- nothing: whose Pokémon or play it is for: a change counts whenever what it changes is wanted, and the engine says for whom it holds

</details>

</details>

## The game's own actions

Plays in the same form as a card's (`GAME`).

- used from: the hand; needs room: the Bench; moves a card that is `Pokemon` and `Stage(Basic)` (yours), chosen, at most 1: the hand → the Bench
- used from: the hand; moves a card that is `Pokemon` and `Evolution` (yours), chosen, at most 1: the hand → on top of the Pokémon it evolves from
- used from: the hand; limit: one Energy from the hand a turn; moves a card that is `Energy` (yours), chosen, at most 1: the hand → attached to a Pokémon
- used from: the hand; needs room: attached to a Pokémon; moves a card that is `Tool` (yours), chosen, at most 1: the hand → attached to a Pokémon
- used from: the hand; limit: one Stadium card a turn; moves a card that is `Stadium` (yours), chosen, at most 1: the hand → the Stadium's place; moves a card that is `Stadium` (either player's), every one, at most 1: the Stadium's place → the discard pile
- used from: the Active Spot; limit: one retreat a turn; needs what this lets, asked of the engine: makes a Retreat Cost less; needs what this lets, asked of the engine: changes the Active's Special Conditions; moves a card that is `Energy` (yours), chosen: attached to the Active → the discard pile; moves any card (yours), chosen, at most 1: the Bench → the Active Spot; moves any card (yours), every one, at most 1: the Active Spot → the Bench
